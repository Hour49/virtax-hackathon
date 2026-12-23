//! Making, leasing, sleeping, waking and removing forks, and the room they need.
//!
//! Only the signatures are here. `tests/machines` says what they have to do.

use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::release::AppSource;
use yours_core::ids::{OperationId, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::operation::{Hook, Outcome, Resume, RunError};
use yours_core::ports::fleet::{Fleet, FleetError, NewBuild, Retire, TestWorld, WorldCopy};
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Networks, PlatformError, Points, Size,
};
use yours_core::ports::system::{Clock, Ids};
use yours_core::serves::{Serves, World};

/// Everything that the fleet reaches outside of itself.
#[derive(Clone)]
pub struct Outside {
    pub machines: Arc<dyn Machines>,
    pub points: Arc<dyn Points>,
    pub networks: Arc<dyn Networks>,
    pub disks: Arc<dyn Disks>,
    pub capacity: Arc<dyn Capacity>,
    pub dialer: Arc<dyn Dialer>,
    pub workspace: Arc<dyn Workspace>,
    pub ledger: Arc<dyn Ledger>,
    /// Says how long a fork has been idle. Waiting uses tokio's time, which never goes back.
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// Around every step of an operation. `NoHook` in the real program.
    pub hook: Arc<dyn Hook>,
}

/// The starting values are guesses until they are measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The size of the machine that a base is made from. Every fork has it too.
    pub app: Size,
    /// The time limit of one question to the health page. The first packets of a new fork can get
    /// lost, so it is short, and the fleet asks again.
    pub health_try: Duration,
    /// How long `lease` waits before it says `StillStarting`. The start goes on.
    pub answer_within: Duration,
    /// How long a new or woken machine has until its health page answers. After that it is
    /// `CannotStart`, and the machine is removed.
    pub start_within: Duration,
    /// How long `retire` waits for open leases.
    pub lease_limit: Duration,
    /// A private fork that was idle for so long goes to sleep.
    pub sleep_after: Duration,
    /// A private fork that was idle for so long, asleep or not, is removed.
    pub remove_after: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            app: Size {
                processors: 1,
                memory_bytes: 256 << 20,
            },
            health_try: Duration::from_millis(300),
            answer_within: Duration::from_secs(5),
            start_within: Duration::from_secs(30),
            lease_limit: Duration::from_secs(30),
            sleep_after: Duration::from_secs(10 * 60),
            remove_after: Duration::from_secs(24 * 60 * 60),
        }
    }
}

/// The real `Fleet`. It needs a tokio runtime with time. What it knows is in the ledger, so a new
/// one goes on where the one before a restart stopped.
pub struct MachineFleet {
    outside: Outside,
    settings: Settings,
}

fn not_built_yet() -> PlatformError {
    PlatformError::Refused {
        why: "crates/fleet is not built yet".to_owned(),
    }
}

impl MachineFleet {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self { outside, settings }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Regular work: private forks that are idle go to sleep and are removed in the end, by the two
    /// times in the settings (W3-3 brings the smart rule). It also goes on with removals that failed
    /// before. One fork that fails does not stop the others: the answer is then the first error.
    pub async fn tidy(&self) -> Result<(), FleetError> {
        let _ = &self.outside;
        Err(not_built_yet().into())
    }

    /// Ends an operation of this fleet that a crash or a missing answer left open. For the recovery
    /// at start and the regular cleanup (W2-10), which decide `how`.
    pub async fn resume(&self, operation: &OperationId, how: Resume) -> Result<Outcome, RunError> {
        let why = format!("cannot {how:?} {operation}: {}", not_built_yet());
        Err(LedgerError::Failed { why }.into())
    }
}

impl Fleet for MachineFleet {
    fn build_base<'a>(
        &'a self,
        _: &'a ReleaseId,
        _: &'a AppSource,
    ) -> Answer<'a, PointId, FleetError> {
        Box::pin(async { Err(not_built_yet().into()) })
    }

    fn workspace<'a>(&'a self, _: &'a PointId) -> Answer<'a, Lease, FleetError> {
        Box::pin(async { Err(not_built_yet().into()) })
    }

    fn publish<'a>(&'a self, _: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        Box::pin(async { Err(not_built_yet().into()) })
    }

    fn lease<'a>(&'a self, _: &'a World, _: &'a Serves) -> Answer<'a, Lease, FleetError> {
        Box::pin(async { Err(not_built_yet().into()) })
    }

    fn copy_world<'a>(&'a self, _: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        Box::pin(async { Err(not_built_yet().into()) })
    }

    fn retire<'a>(&'a self, _: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(async { Err(not_built_yet().into()) })
    }
}
