//! Making, leasing, sleeping, waking and removing forks, and the room they need.
//!
//! **A slow machine holds up only itself.** Guests are hostile, so whatever waits for a guest or for a
//! lease holds only the names (`locks.rs`) of the machines that it is about. In the order in which
//! they are taken:
//!
//! | Name | Alone | Shared |
//! |---|---|---|
//! | `WorldsOfUpdate`, `WorldsOfCheck` | retiring all worlds for it | copying one |
//! | `School` | building the base that gets it | |
//! | `Release`, `Version` | building or retiring it | every work on a machine that runs it |
//! | `World` | making or retiring it, work on its database or workspace | |
//! | `App`, a world and whom it serves | every work on that machine | |
//!
//! Nobody waits for a name while holding a later one, so there is no deadlock. Making room and the
//! regular work only try, and pass over a machine that somebody works on. The other locks in here are
//! plain mutexes for a few lines without an `await`.
//!
//! - **Leases:** a request holds its machine's names until its lease is counted, and sleep and removal
//!   need the same names. Giving a lease back needs none. Requests for one machine wait together for
//!   one start.
//! - **Room** (`room.rs`) is reserved before a machine starts or wakes, and no lock is held for it.
//! - **After a crash or a lost answer** (`unfinished.rs`), an operation keeps its names on paper. Who
//!   needs one of them ends the operation first. The recovery (W2-10) does it for all of them.
//!   Once the machines of a removal are gone, a disk or a network that is left holds up nobody.

mod activity;
mod build;
mod cleanup;
mod compare;
mod coordinator;
mod decisions;
mod lifecycle;
mod locks;
mod operations;
mod records;
mod resources;
mod room;
mod steps;
mod unfinished;

#[cfg(test)]
mod tests;

pub(crate) use compare::Unreadable;

use crate::policy::Costs;
use crate::recover::Pass;
use build::NewBase;
use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::release::AppSource;
use yours_core::ids::{OperationId, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::operation::{Hook, Outcome, Resume, RunError};
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Capacity, Disks, Machines, Networks, Points, Size};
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
    /// The size of the machine that a base is made from. App points must match it.
    pub app: Size,
    /// The declared size of a copied database. Its source point must match this size.
    pub database: Size,
    /// The time limit of the first questions to the health page. The first packets of a new fork can
    /// get lost, so it is short, and the fleet asks again. After a few without an answer, each later one
    /// gets twice the time of the one before.
    pub health_try: Duration,
    /// How long `lease` waits before it says `StillStarting`. The start goes on.
    pub answer_within: Duration,
    /// How long a new or woken machine has until its health page answers. After that it is
    /// `CannotStart`, and the machine is removed.
    pub start_within: Duration,
    /// How long `retire` waits for open leases.
    pub lease_limit: Duration,
    /// A private fork that was idle for so long goes to sleep. This and the next one come from what a fork costs
    /// (`policy.rs`).
    pub sleep_after: Duration,
    /// A private fork that was idle for so long, asleep or not, is removed.
    pub remove_after: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        let idle = Costs::default().times();
        Self {
            app: Size {
                processors: 1,
                memory_bytes: 256 << 20,
            },
            database: Size {
                processors: 1,
                memory_bytes: 512 << 20,
            },
            health_try: Duration::from_millis(300),
            answer_within: Duration::from_secs(5),
            start_within: Duration::from_secs(30),
            lease_limit: Duration::from_secs(30),
            sleep_after: idle.sleep_after,
            remove_after: idle.remove_after,
        }
    }
}

/// Use one for the whole program: two would not see each other's leases.
#[derive(Clone)]
pub struct MachineFleet {
    inner: Arc<coordinator::Coordinator>,
}

impl MachineFleet {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self {
            inner: Arc::new(coordinator::Coordinator::new(outside, settings)),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.inner.settings
    }

    /// Applies idle limits and continues interrupted removals. A failure on one fork does not
    /// prevent work on the others; returns the first error.
    pub async fn tidy(&self) -> Result<(), FleetError> {
        let inner = self.inner.clone();
        coordinator::wait(tokio::spawn(async move { inner.tidy().await })).await
    }

    /// Virtax against the ledger: what is left over goes, and what is lost is written down.
    pub(crate) async fn compare(
        &self,
        live: &dyn LiveDatabase,
        unreadable: &Unreadable,
        pass: &mut Pass,
    ) {
        self.inner.compare(live, unreadable, pass).await;
    }

    /// W2-10 chooses whether an interrupted operation should finish or be undone.
    pub async fn resume(&self, operation: &OperationId, how: Resume) -> Result<Outcome, RunError> {
        self.inner.resume(operation, how).await
    }
}

impl Fleet for MachineFleet {
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        let inner = self.inner.clone();
        let base = NewBase {
            release: release.clone(),
            app: app.clone(),
            school: school.clone(),
        };
        Box::pin(async move {
            coordinator::wait(tokio::spawn(async move { inner.build_base(base).await })).await
        })
    }

    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        let (inner, from) = (self.inner.clone(), from.clone());
        Box::pin(async move {
            coordinator::wait(tokio::spawn(async move { inner.workspace(from).await })).await
        })
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        let (inner, build) = (self.inner.clone(), build.clone());
        Box::pin(async move {
            coordinator::wait(tokio::spawn(async move { inner.publish(build).await })).await
        })
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        Box::pin(self.inner.lease((world.clone(), serves.clone())))
    }

    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        let (inner, copy) = (self.inner.clone(), copy.clone());
        Box::pin(async move {
            coordinator::wait(tokio::spawn(async move { inner.copy_world(copy).await })).await
        })
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        Box::pin(self.inner.free_room())
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        let (inner, what) = (self.inner.clone(), what.clone());
        Box::pin(async move {
            coordinator::wait(tokio::spawn(async move { inner.retire(what).await })).await
        })
    }
}
