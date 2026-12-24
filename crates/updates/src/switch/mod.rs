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

use super::plan::{Refused, Versions};
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::release::Migration;
use yours_core::ids::{MachineId, OperationId, PointId, UpdateId};
use yours_core::operation::{RunError, Runner, StepError};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::platform::{PlatformError, Points, Tag};
use yours_core::ports::router::PageGate;

/// The kind of the operation in the ledger. `recover` looks for it, and leaves all others alone.
pub const KIND: &str = "updates/switch";

/// The machine that the live database runs in. Its points are made and removed through `Points`.
pub trait LiveDatabase: Send + Sync {
    /// The one that the data service talks to now.
    fn machine(&self) -> Answer<'_, MachineId, PlatformError>;

    /// Stops the live database and starts one from this point in its place. Everything that was
    /// changed since then is gone. Done when the data service talks to the new one and nothing can
    /// reach the old one any more. Saving is paused in it, because it was when the point was taken.
    ///
    /// What it creates carries the tag. After `Unknown` or a crash it is called again with the same
    /// tag and point: then it finishes what it had begun.
    fn go_back<'a>(&'a self, point: &'a PointId, tag: &'a Tag) -> Answer<'a, (), StepError>;
}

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
}

impl Switcher {
    pub fn new(parts: Parts) -> Self {
        Self { parts }
    }

    /// Carries out the switch. The update has to be `Ready`, and is `Done` or `Stopped` afterwards.
    /// Only if the program ends right at the beginning, it can still be `Ready`: then it can be tried
    /// again, under a new operation.
    ///
    /// When a step fails, or gives no answer, it asks the live database itself and goes the right
    /// way: `NotOver` comes only if that gives no clear answer either, or if something fails on the
    /// way back or after the switch. Dropping the future is the same as a crash.
    pub async fn switch(&self, order: &Order) -> Result<Ended, SwitchFailed> {
        let _ = (&self.parts, order);
        not_built()
    }

    /// Ends a switch that was cut off. It is called at every start, while the router's gate is still
    /// closed, and again after `NotOver`. It goes back if the switch never happened, and forward if
    /// it did. It needs nothing but the ledger and the live database.
    ///
    /// `None`: there was none to end. The pages are let in then, too. While a switch is running in
    /// this program, the answer is `RunError::AlreadyRunning`, and nothing is touched.
    pub async fn recover(&self) -> Result<Option<Ended>, RunError> {
        not_built()
    }
}

/// Goes away with the first real code.
#[allow(clippy::panic)]
fn not_built<T>() -> T {
    panic!("the switch is not built yet")
}
