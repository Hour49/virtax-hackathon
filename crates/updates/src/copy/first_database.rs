//! The first machine of the live database. Every later one comes from a point (`LiveMachine`).

use super::steps::failed;
use super::{LiveMachine, SchoolMaker, damaged, named};
use serde_json::Value;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::{MachineId, OperationId, ReleaseId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{
    Found, Made, NewOperation, Outcome, Resume, RunError, Runner, SoFar, Step, StepError,
};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::platform::{Disks, Networks, Tag, Which};
use yours_core::ports::system::Clock;
use yours_core::serves::World;

/// The kind of the operation that makes it.
pub const KIND: &str = "updates/first-database";
const MAKE: &str = "make the machine";

#[derive(Clone)]
pub struct FirstParts {
    pub runner: Arc<Runner>,
    pub ledger: Arc<dyn Ledger>,
    /// The live database begins with the same school as the test worlds.
    pub schools: Arc<dyn SchoolMaker>,
    pub disks: Arc<dyn Disks>,
    pub networks: Arc<dyn Networks>,
    pub clock: Arc<dyn Clock>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FirstFailed {
    /// Nothing was done.
    #[error("the ledger has a live database already: {machine}")]
    AlreadyThere { machine: MachineId },
    /// Nothing is left of it. Try again.
    #[error("there is no live database: {why}")]
    NotMade { why: String },
    /// Something may be left. Try again, and that is cleared up first.
    #[error("it is not over: {why}")]
    NotOver { why: StepError },
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Run(#[from] RunError),
}

/// Makes the live database and writes it into the ledger. If it was cut off, call it again: it takes
/// away what is half made and begins anew, or finishes what was only not written down as done. Never
/// call it twice at the same moment, and never next to a running program.
pub async fn first_database(
    parts: &FirstParts,
    release: &ReleaseId,
    operation: &OperationId,
) -> Result<MachineId, FirstFailed> {
    let open = parts.ledger.open_operations().await?;
    for earlier in open.iter().filter(|one| one.kind == KIND) {
        let steps = steps(parts, &named(earlier)?);
        let resumed = parts.runner.resume(&earlier.id, &steps, Resume::Undo);
        match resumed.await? {
            Outcome::Done(made) => return its_machine(&earlier.id, made.get(MAKE)),
            Outcome::Undone { .. } => {}
            Outcome::StillOpen { why, .. } => return Err(FirstFailed::NotOver { why }),
        }
    }
    let rows = LiveMachine::rows_in(&*parts.ledger).await?;
    if let Some(row) = rows.into_iter().next() {
        return Err(FirstFailed::AlreadyThere { machine: row.id });
    }
    let new = NewOperation {
        id: operation.clone(),
        kind: KIND.to_owned(),
        input: Value::String(release.as_str().to_owned()),
    };
    let steps = steps(parts, release);
    let outcome = parts.runner.start(new, &steps).await?;
    let (outcome, first) = match outcome {
        // Once more by itself: it is taken back, or finished if only the last answer got lost.
        Outcome::StillOpen { why, .. } => {
            let again = parts.runner.resume(operation, &steps, Resume::Undo);
            (again.await?, Some(why))
        }
        Outcome::Done(_) | Outcome::Undone { .. } => (outcome, None),
    };
    match outcome {
        Outcome::Done(made) => its_machine(operation, made.get(MAKE)),
        Outcome::Undone { why } => {
            let why = first.or(why).map(|why| why.to_string());
            let why = why.unwrap_or_else(|| "it was cut off".to_owned());
            Err(FirstFailed::NotMade { why })
        }
        Outcome::StillOpen { why, .. } => Err(FirstFailed::NotOver { why }),
    }
}

fn its_machine(operation: &OperationId, made: Option<&Made>) -> Result<MachineId, FirstFailed> {
    let id = made.and_then(Value::as_str).unwrap_or_default();
    Ok(MachineId::new(id).map_err(|error| damaged(operation, error))?)
}

fn steps(parts: &FirstParts, release: &ReleaseId) -> Vec<Box<dyn Step>> {
    let (one, other) = (parts.clone(), parts.clone());
    let release = release.clone();
    vec![
        Box::new(Make {
            parts: one,
            release,
        }),
        Box::new(WriteDown(other)),
    ]
}

struct Make {
    parts: FirstParts,
    release: ReleaseId,
}

impl Step for Make {
    fn name(&self) -> &str {
        MAKE
    }

    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(async move {
            let machine = self.parts.schools.make(&self.release, &so_far.tag).await?;
            Ok(Value::String(machine.as_str().to_owned()))
        })
    }

    /// A half-filled one can't be told from a good one, so it is made again.
    fn look<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async { Ok(Found::Unsure) })
    }

    fn undo<'a>(&'a self, so_far: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        self.parts.schools.remove(&so_far.tag)
    }
}

/// From then on it is the live database, and nothing takes it back.
struct WriteDown(FirstParts);

/// Where `Make` is in the plan: what it made has this number in its tag.
const MAKE_STEP: usize = 0;

impl WriteDown {
    fn machine(so_far: &SoFar) -> Result<MachineId, StepError> {
        let made = so_far.made(MAKE).and_then(Value::as_str);
        MachineId::new(made.unwrap_or_default()).map_err(failed)
    }

    /// A machine has one disk and one network. Without a clear answer there is no row, because the
    /// way back removes what the row names.
    fn only<Id>(what: &str, mut found: Vec<Id>) -> Result<Id, StepError> {
        match (found.pop(), found.len()) {
            (Some(one), 0) => Ok(one),
            (_, _) => Err(failed(format!("the machine does not have one {what}"))),
        }
    }
}

impl Step for WriteDown {
    fn name(&self) -> &str {
        "write it down"
    }

    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(async move {
            let parts = &self.0;
            let its = Which::MadeBy(Tag {
                step: MAKE_STEP,
                ..so_far.tag.clone()
            });
            let disks = parts.disks.list(&its).await?;
            let networks = parts.networks.list(&its).await?;
            let row = MachineRecord {
                id: Self::machine(so_far)?,
                world: World::Live,
                purpose: Purpose::Database,
                state: MachineState::Running,
                operation: so_far.tag.operation.clone(),
                disk: Self::only("disk", disks)?.id,
                network: Self::only("network", networks)?.id,
                last_used: parts.clock.now(),
                sleeps: 0,
            };
            let saved = parts.ledger.save_machine(&row).await;
            // It may be stored although the answer is an error.
            saved.map_err(|error| StepError::Unknown {
                why: format!("the ledger: {error}"),
            })?;
            Ok(Value::Null)
        })
    }

    /// The ledger is ours alone and takes one call after the other, so what it shows is final.
    fn look<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async move {
            let row = self.0.ledger.machine(&Self::machine(so_far)?).await;
            match row {
                Ok(Some(_)) => Ok(Found::Done(Value::Null)),
                Ok(None) => Ok(Found::Never),
                Err(error) => Err(StepError::Unknown {
                    why: format!("the ledger: {error}"),
                }),
            }
        })
    }

    fn undo<'a>(&'a self, _: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async { Ok(()) })
    }

    fn is_point_of_no_return(&self) -> bool {
        true
    }
}
