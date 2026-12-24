//! The switch: everybody goes to the new release at one moment, or nobody does (spec 05, "Switch").
//!
//! It is one operation of the `Runner`, so that a crash at any moment leaves something to go on
//! from. **Only the live database can say whether the switch happened.** `ReleaseState::live` takes
//! the lock of the switch, so its answer is final: it happened, or it can't happen any more. Reads
//! without that lock, such as `everyone`, prove nothing, and neither does the ledger.
//!
//! Until the switch, everything can be taken back. After it, nothing goes back to the point any
//! more, also when everything else fails, because newer saves would be lost.
//!
//! What it leaves to the run of the update (W2-14): the machines and points of the new release after
//! a switch that never happened, the clean points of old versions (a later try can still need them),
//! and `plan::cannot_start`.

mod steps;

use super::copy;
use super::pause::OnePause;
use super::plan::{Refused, Versions};
use serde_json::Value;
use std::sync::Arc;
use yours_core::formats::release::Migration;
use yours_core::ids::{OperationId, UpdateId};
use yours_core::operation::{
    NewOperation, Operation, Outcome, Resume, RunError, Runner, Step, StepError,
};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::Points;
use yours_core::ports::router::PageGate;
use yours_core::ports::updates::OpenYeses;
use yours_core::version::{UpdateRecord, UpdateState};

/// The kind of the operation in the ledger. `recover` looks for it, and leaves all others alone.
pub const KIND: &str = "updates/switch";

/// What the switch works with.
#[derive(Clone)]
pub struct Parts {
    pub runner: Arc<Runner>,
    pub ledger: Arc<dyn Ledger>,
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub pages: Arc<dyn PageGate>,
    pub points: Arc<dyn Points>,
    pub database: Arc<dyn LiveDatabase>,
    pub fleet: Arc<dyn Fleet>,
    pub yeses: Arc<dyn OpenYeses>,
    /// The same one as in the copy.
    pub one_pause: OnePause,
}

/// Which update to switch to. The ledger has the rest.
#[derive(Debug, Clone)]
pub struct Order {
    pub update: UpdateId,
    /// A new ID for each switch. The live database keeps it as `last_switch`.
    pub operation: OperationId,
    /// The versions as they were tested. Where each person goes follows from them and from the rows
    /// of the live database, read once nobody can change them any more.
    pub versions: Versions,
    /// The database changes of the new release, in order.
    pub migrations: Vec<Migration>,
}

/// How a switch ended. In the first two cases, both gates are open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The new release is live. The old machines are gone, and so is the point.
    NewRelease,
    /// It did not happen and can't happen any more. The live app is as it was, with every save.
    OldRelease { why: String },
    /// It can't go on now: `recover` has to be called again, and the owner has to hear about it. If
    /// the new release is known to be live and usable, the gates are open and only the clearing up
    /// is left. In every other case they stay closed.
    NotOver { step: String, why: StepError },
}

/// The switch did not run, or was cut off. After `Run`, it is as after a crash: call `recover`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SwitchFailed {
    /// Nothing was done. A copy of the live system is being taken, or one that was cut off is not
    /// ended yet: `copy::KIND` is among the open operations. Try again.
    #[error("saving is paused for a copy")]
    Paused,
    /// Nothing was done.
    #[error("the ledger has no such update")]
    NoSuchUpdate,
    /// Nothing was done. For example, the update is not `Ready`.
    #[error(transparent)]
    Refused(#[from] Refused),
    /// Nothing was done.
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Run(#[from] RunError),
}

pub struct Switcher {
    parts: Parts,
    /// Taken by `switch` and by `recover`. So a repair never lets pages in that a switch holds.
    busy: OnePause,
}

impl Switcher {
    pub fn new(parts: Parts) -> Self {
        Self {
            parts,
            busy: OnePause::default(),
        }
    }

    /// Carries out the switch. The update has to be `Ready`, and is `Done` or `Stopped` afterwards.
    /// Only if the program ends right at the beginning, it can still be `Ready`: then it can be tried
    /// again, under a new operation.
    ///
    /// When a step fails, or gives no answer, it asks the live database itself and goes the right
    /// way: `NotOver` comes only if that gives no clear answer either, or if something fails on the
    /// way back or after the switch. Dropping the future is the same as a crash.
    pub async fn switch(&self, order: &Order) -> Result<Ended, SwitchFailed> {
        let pausing = self.parts.one_pause.take();
        let _pausing = pausing.ok_or(SwitchFailed::Paused)?;
        let _busy = self.busy.take().ok_or(RunError::AlreadyRunning)?;
        let open = self.parts.ledger.open_operations().await?;
        if open.iter().any(|operation| operation.kind == copy::KIND) {
            return Err(SwitchFailed::Paused);
        }
        if open.iter().any(|operation| operation.kind == KIND) {
            // It was cut off, and has to be ended first.
            return Err(RunError::AlreadyRunning.into());
        }
        let record = self.parts.ledger.update(&order.update).await?;
        let record = record.ok_or(SwitchFailed::NoSuchUpdate)?;
        if record.state != UpdateState::Ready {
            return Err(Refused::WrongState(record.state).into());
        }
        let new = NewOperation {
            id: order.operation.clone(),
            kind: KIND.to_owned(),
            input: Value::String(record.id.as_str().to_owned()),
        };
        let steps = steps::steps(&self.parts, &record, Some(order.clone()));
        let outcome = self.parts.runner.start(new, &steps).await?;
        Ok(self.end(&order.operation, &steps, outcome).await?)
    }

    /// Ends a switch that was cut off. It is called at every start, while the router's gate is still
    /// closed, and again after `NotOver`. It goes back if the switch never happened, and forward if
    /// it did. It needs nothing but the ledger and the live database.
    ///
    /// `None`: there was none to end. The pages are let in then, too. While a switch is running in
    /// this program, the answer is `RunError::AlreadyRunning`, and nothing is touched.
    pub async fn recover(&self) -> Result<Option<Ended>, RunError> {
        let _busy = self.busy.take().ok_or(RunError::AlreadyRunning)?;
        // If it is free, no copy begins while this goes on.
        let _pausing = self.parts.one_pause.take();
        let open = self.parts.ledger.open_operations().await?;
        let Some(operation) = open.into_iter().find(|operation| operation.kind == KIND) else {
            self.parts.pages.open();
            return Ok(None);
        };
        let record = self.update_of(&operation).await?;
        let steps = steps::steps(&self.parts, &record, None);
        let runner = &self.parts.runner;
        let outcome = runner.resume(&operation.id, &steps, Resume::Undo).await?;
        self.end(&operation.id, &steps, outcome).await.map(Some)
    }

    /// `Undo` takes back what never happened, and finishes what did. If a step got no answer, this
    /// finds out which of the two it is. If one failed, it is tried once more.
    async fn end(
        &self,
        id: &OperationId,
        steps: &[Box<dyn Step>],
        outcome: Outcome,
    ) -> Result<Ended, RunError> {
        let (outcome, first) = match outcome {
            Outcome::StillOpen { why, .. } => {
                let again = self.parts.runner.resume(id, steps, Resume::Undo).await?;
                (again, Some(why))
            }
            Outcome::Done(_) | Outcome::Undone { .. } => (outcome, None),
        };
        Ok(match outcome {
            Outcome::Done(_) => {
                // The last step did this already, if it ran in this program.
                self.parts.pages.open();
                Ended::NewRelease
            }
            Outcome::Undone { why } => {
                self.parts.pages.open();
                let why = why.or(first).map(|why| why.to_string());
                let why = why.unwrap_or_else(|| "it was cut off before the switch".to_owned());
                Ended::OldRelease { why }
            }
            Outcome::StillOpen { step, why } => Ended::NotOver { step, why },
        })
    }

    async fn update_of(&self, operation: &Operation) -> Result<UpdateRecord, LedgerError> {
        let id = serde_json::from_value(operation.input.clone());
        let id: UpdateId = id.map_err(|error| LedgerError::Damaged {
            why: format!("the switch {}: {error}", operation.id),
        })?;
        let record = self.parts.ledger.update(&id).await?;
        record.ok_or(LedgerError::Missing)
    }
}
