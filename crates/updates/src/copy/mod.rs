//! The copy of the live system that an update is tested on (spec 05, "Copy").
//!
//! 1. `Copier::take` pauses saving, takes a point of the live database and lets saving go on. People
//!    wait meanwhile, so it gives up after a short time, and then nothing has changed.
//! 2. `Copier::world` starts a test world from that point, as often as the update needs one.
//! 3. `Copier::clear` removes all of it.
//! 4. `Copier::school` makes the point with the invented school that every release needs.
//!
//! `LiveMachine` is the real `LiveDatabase`: the way back of a switch.
//!
//! **A copy begins with the memory of the live database,** also with the connections that were open
//! in it. They hold their locks, and nobody may use them. `Connections` ends them first.

use super::pause::OnePause;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId, TestWorldId, UpdateId};
use yours_core::operation::{RunError, Runner, StepError};
use yours_core::ports::fleet::{Fleet, FleetError, TestWorld};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{ReleaseState, StoreError};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Disks, Machines, Networks, PlatformError, Points, Tag};
use yours_core::serves::{Serves, World};

/// The kind of the operation that takes a copy. While one is open, no switch may begin.
pub const KIND: &str = "updates/copy";
/// The kind of the operation that makes the test school of a release.
pub const SCHOOL: &str = "updates/school";

/// How long people wait at most (starting value: 5 seconds).
pub trait PauseLimit: Send + Sync {
    /// Called when the pause begins, before the gate is closed: whoever saves waits from then on.
    /// Done when it has lasted long enough.
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// Which database the data service talks to, in each world.
pub trait Connections: Send + Sync {
    /// From now on, `world` is the database in this machine. First it ends every connection that
    /// this database had in its memory, with what they had begun. Then it opens new ones, to this
    /// machine and no other. Done when none of ours to an earlier machine of this world is left.
    /// Repeating it does no harm.
    fn connect<'a>(
        &'a self,
        world: &'a World,
        machine: &'a MachineId,
    ) -> Answer<'a, (), StoreError>;

    /// `world` has no database from now on: every call about it fails, and none goes to another
    /// world. For a world without one it is a success.
    fn disconnect<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError>;
}

/// Makes the database of the test school.
pub trait SchoolMaker: Send + Sync {
    /// A new machine whose database has this release's schema and the invented school, and has never
    /// seen anything of the live one. No connection to it is open. Everything carries the tag.
    fn make<'a>(&'a self, release: &'a ReleaseId, tag: &'a Tag)
    -> Answer<'a, MachineId, StepError>;

    /// Removes the machine, its disk and its network, also a half-made one: whatever carries the
    /// tag, but no point. Repeating it does no harm.
    fn remove<'a>(&'a self, tag: &'a Tag) -> Answer<'a, (), StepError>;
}

/// What the copy works with.
#[derive(Clone)]
pub struct Parts {
    pub runner: Arc<Runner>,
    pub ledger: Arc<dyn Ledger>,
    pub release: Arc<dyn ReleaseState>,
    pub points: Arc<dyn Points>,
    pub database: Arc<dyn LiveDatabase>,
    pub fleet: Arc<dyn Fleet>,
    pub connections: Arc<dyn Connections>,
    pub schools: Arc<dyn SchoolMaker>,
    pub limit: Arc<dyn PauseLimit>,
    /// The same one as in the switch.
    pub one_pause: OnePause,
}

/// What came of taking a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    /// It is ready, and saving goes on. Every save from before the pause is in it, and none from
    /// after it. Saving is paused in the copy.
    Point(PointId),
    /// It took too long, or something failed. Saving goes on, and nothing is left. Try later, under
    /// a new operation.
    GivenUp { why: String },
    /// Call `recover` again. If only the clearing up is left, saving goes on already.
    NotOver { step: String, why: StepError },
}

/// Nothing was done, except after `Run`: that is as after a crash, so call `recover`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CopyFailed {
    /// A switch or another copy is running, or was cut off and has not ended.
    #[error("saving is paused by something else")]
    Paused,
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Run(#[from] RunError),
}

/// What `recover` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recovered {
    /// No copy and no school was cut off. Nothing was touched.
    Nothing,
    /// Saving goes on. A copy that was complete is kept, and everything else of it is gone.
    Ended,
    NotOver {
        step: String,
        why: StepError,
    },
}

/// Nothing of the world is left. Only when removing it failed too, or when the fleet gave no answer
/// and nobody can name the world, `clear` has to do it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorldFailed {
    #[error("the update has no point of the live database")]
    NoPoint,
    /// The fleet named the machine of the live database. It was not touched.
    #[error("the database of the test world is the live one")]
    NotACopy,
    #[error("saving is not paused in the copy")]
    NotPaused,
    #[error(transparent)]
    Fleet(#[from] FleetError),
    #[error(transparent)]
    Points(#[from] PlatformError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SchoolFailed {
    /// Somebody is making it now, or was cut off: then `recover` ends it.
    #[error("the test school is being made")]
    Busy,
    /// Nothing is left of it. Try again under a new operation.
    #[error("there is no test school: {why}")]
    NotMade { why: String },
    /// Call `recover`.
    #[error("the test school is not over: {why}")]
    NotOver { why: StepError },
    #[error(transparent)]
    Points(#[from] PlatformError),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Run(#[from] RunError),
}

pub struct Copier {
    parts: Parts,
}

impl Copier {
    pub fn new(parts: Parts) -> Self {
        Self { parts }
    }

    /// Takes the point that all test worlds of this update start from. If it has one already, that
    /// is the answer, and nobody waits a second time: the point's tag names the operation, and the
    /// operation names the update.
    ///
    /// Dropping the future is the same as a crash: `recover` lets saving go on.
    pub async fn take(
        &self,
        update: &UpdateId,
        operation: &OperationId,
    ) -> Result<Taken, CopyFailed> {
        let _ = (&self.parts, update, operation);
        not_built()
    }

    /// Ends what was cut off: a copy, or the making of a school. Called at every start, and again
    /// after `NotOver`. Saving is the first thing that goes on. A pause that belongs to a switch is
    /// left alone.
    pub async fn recover(&self) -> Result<Recovered, RunError> {
        not_built()
    }

    /// A fresh test world, from the update's point and this clean point of an app. The data service
    /// is connected to it, and nothing else ever was. Saving is still paused in it. The caller makes
    /// the database changes there if the world needs them, and then opens its gate.
    pub async fn world(
        &self,
        update: &UpdateId,
        app: &PointId,
        serves: &Serves,
    ) -> Result<TestWorld, WorldFailed> {
        let _ = (update, app, serves);
        not_built()
    }

    /// Before the next version is tested, its worlds start fresh. Repeating it does no harm.
    pub async fn drop_world(&self, world: &TestWorldId) -> Result<(), WorldFailed> {
        let _ = world;
        not_built()
    }

    /// Everything of the update's copy is gone: each world, also a half-made one, and the point. For
    /// the end of an update, also one that was called off. Call `recover` first if something was cut
    /// off. Repeating it does no harm.
    pub async fn clear(&self, update: &UpdateId) -> Result<(), WorldFailed> {
        let _ = update;
        not_built()
    }

    /// The clean point of this release's test school, for `Fleet::build_base`. It is made once: if
    /// the release has a base, it is the one in there, and otherwise the one that was made before.
    pub async fn school(
        &self,
        release: &ReleaseId,
        operation: &OperationId,
    ) -> Result<PointId, SchoolFailed> {
        let _ = (release, operation);
        not_built()
    }
}

/// What the way back needs.
#[derive(Clone)]
pub struct MachineParts {
    pub ledger: Arc<dyn Ledger>,
    pub machines: Arc<dyn Machines>,
    pub points: Arc<dyn Points>,
    pub networks: Arc<dyn Networks>,
    pub disks: Arc<dyn Disks>,
    pub connections: Arc<dyn Connections>,
    pub clock: Arc<dyn yours_core::ports::system::Clock>,
}

/// The machine of the live database. The ledger says which one it is: the row of a `Database` in the
/// live world that is `Running`. There is never more than one.
///
/// The way back disconnects the data service before anything else, and connects it again only when the
/// new machine runs and is in the ledger. So no save can go to the old one meanwhile. The old
/// machine, its disk and its network are gone in the end.
pub struct LiveMachine {
    parts: MachineParts,
}

impl LiveMachine {
    pub fn new(parts: MachineParts) -> Self {
        Self { parts }
    }
}

impl LiveDatabase for LiveMachine {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        let _ = &self.parts;
        not_built()
    }

    fn go_back<'a>(&'a self, point: &'a PointId, tag: &'a Tag) -> Answer<'a, (), StepError> {
        let _ = (point, tag);
        not_built()
    }
}

/// Goes away with the first real code.
#[allow(clippy::panic)]
fn not_built<T>() -> T {
    panic!("the copy is not built yet")
}
