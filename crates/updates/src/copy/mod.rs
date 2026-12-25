//! The copy of the live system that an update is tested on (spec 05, "Copy").
//!
//! 1. `Copier::take` holds the saves in the router and pauses saving in the live database, takes a
//!    point of it and lets saving go on. People wait meanwhile, so it gives up after a short time, and
//!    then nothing has changed.
//! 2. `Copier::world` starts a test world from that point, as often as the update needs one.
//! 3. `Copier::clear` removes all of it.
//! 4. `Copier::school` makes the point with the invented school that every release needs.
//!
//! **Why saves pause, although a point is consistent without it.** In our test on virtax, no copy had half a save
//! (`spikes/live/README.md`, "Postgres"). But the call that takes a point returns before the memory is taken: saves
//! that were sent up to 127 ms later were in the copies. So only a closed gate tells which saves are in the point.
//! It also keeps copies of one point the same: a save of one statement that was on its way was finished by each
//! copy on its own, with another time. And a copy begins with its gate closed, so nobody saves in it too early.
//!
//! `LiveMachine` is the real `LiveDatabase`: the way back of a switch. `first_database` makes the
//! machine that everything begins with.
//!
//! **A copy begins with the memory of the live database,** also with the connections that were open
//! in it. They hold their locks, and nobody may use them. `Connections` ends them first
//! (`end_old_connections` in `crates/adapters/postgres/src/v1/worlds.rs`). `steps.rs` has the steps in their order.

mod first_database;
mod live_machine;
mod school_machine;
mod steps;

pub use first_database::{FirstFailed, FirstParts, KIND as FIRST, first_database};
pub use live_machine::LiveMachine;
pub use school_machine::{SchoolFiller, SchoolMachine, SchoolParts};

use super::pause::OnePause;
use super::switch;
use serde_json::Value;
use std::collections::BTreeMap;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;
use yours_core::Answer;
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId, TestWorldId, UpdateId};
use yours_core::operation::{
    NewOperation, Operation, OperationState, Outcome, Resume, RunError, Runner, Step, StepError,
};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::{
    Fleet, FleetError, MadeFor, Retire, SecondApp, TestWorld, WorldCopy,
};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{Gate, ReleaseState, StoreError};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Disks, Machines, Networks, PlatformError, Points, Tag, Which};
use yours_core::ports::router::PageGate;
use yours_core::serves::{Serves, World};

/// The kind of the operation that takes a copy. While one is open, no switch may begin.
pub const KIND: &str = "updates/copy";
/// The kind of the operation that makes the test school of a release.
pub const SCHOOL: &str = "updates/school";

/// How long people wait at most: for a whole copy (starting value: 5 seconds), or for the point of a switch (8).
pub trait PauseLimit: Send + Sync {
    /// The time begins with this call: in a copy before the first save is held, and in a switch right before its
    /// point is taken. Done when it has lasted long enough.
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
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
    /// The router's gate. It holds saves before the database is paused, and lets them go only when the
    /// database takes them again. The pages of a switch are not the copy's business.
    pub pages: Arc<dyn PageGate>,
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
    /// One test school at a time, before the ledger knows of it.
    making: OnePause,
    /// The worlds that the data service may be connected to. Its connections are gone after a restart
    /// too.
    worlds: Mutex<BTreeMap<TestWorldId, UpdateId>>,
}

impl Copier {
    pub fn new(parts: Parts) -> Self {
        Self {
            parts,
            making: OnePause::default(),
            worlds: Mutex::default(),
        }
    }

    /// Takes the point that all test worlds of this update start from: its newest copy, as the update's row
    /// says. If it has that one already, it is the answer, and nobody waits a second time: the point's tag
    /// names the operation, and the operation names the copy.
    ///
    /// Dropping the future is the same as a crash: `recover` lets saving go on.
    pub async fn take(
        &self,
        update: &UpdateId,
        operation: &OperationId,
    ) -> Result<Taken, CopyFailed> {
        let parts = &self.parts;
        let _pausing = parts.one_pause.take().ok_or(CopyFailed::Paused)?;
        let open = parts.ledger.open_operations().await?;
        if open
            .iter()
            .any(|one| [KIND, switch::KIND].contains(&&*one.kind))
        {
            return Err(CopyFailed::Paused);
        }
        let name = self.newest_copy(update).await?;
        match self.complete_point(KIND, &name).await {
            Ok(Some(point)) => return Ok(Taken::Point(point)),
            Ok(None) => {}
            Err(NotFound::Points(error)) => {
                let why = error.to_string();
                return Ok(Taken::GivenUp { why });
            }
            Err(NotFound::Ledger(error)) => return Err(error.into()),
        }
        let new = NewOperation {
            id: operation.clone(),
            kind: KIND.to_owned(),
            input: Value::String(name),
        };
        let steps = steps::copy(parts);
        // Counted from here, because whoever saves waits from the first try to close the gate.
        let limit = parts.limit.over();
        let outcome = match before(limit, parts.runner.start(new, &steps)).await {
            Some(outcome) => outcome?,
            // The call that takes so long was dropped. That is as after a crash.
            None => Outcome::StillOpen {
                step: String::new(),
                why: StepError::Failed {
                    why: "people waited for too long".to_owned(),
                },
            },
        };
        Ok(match self.end(operation, &steps, outcome).await? {
            End::Point(point) => Taken::Point(point),
            End::Nothing { why } => Taken::GivenUp { why },
            End::NotOver { step, why } => Taken::NotOver { step, why },
        })
    }

    /// Ends what was cut off: a copy, or the making of a school. Called at every start, and again
    /// after `NotOver`. Saving is the first thing that goes on. A pause that belongs to a switch is
    /// left alone.
    pub async fn recover(&self) -> Result<Recovered, RunError> {
        let parts = &self.parts;
        // A copy that was cut off may still pause. If somebody else has it, they say so.
        let _pausing = parts.one_pause.take();
        let open = parts.ledger.open_operations().await?;
        let of_kind = |kind| open.iter().filter(move |one| one.kind == kind);
        let mut recovered = Recovered::Nothing;
        for operation in of_kind(KIND).chain(of_kind(SCHOOL)) {
            let steps = if operation.kind == KIND {
                steps::copy(parts)
            } else {
                steps::school(parts, &named(operation)?)
            };
            let resumed = parts.runner.resume(&operation.id, &steps, Resume::Undo);
            let end = self.end(&operation.id, &steps, resumed.await?).await?;
            recovered = match (recovered, end) {
                // The first one that is not over is the answer.
                (before @ Recovered::NotOver { .. }, _) => before,
                (_, End::NotOver { step, why }) => Recovered::NotOver { step, why },
                (_, End::Point(_) | End::Nothing { .. }) => Recovered::Ended,
            };
        }
        Ok(recovered)
    }

    /// A copy or a switch is at work now, so whoever saves may be waiting. Whatever is dropped then leaves them
    /// waiting until `recover`.
    pub fn is_pausing(&self) -> bool {
        self.parts.one_pause.is_taken()
    }

    /// `Undo` finishes a point that is complete, and takes everything else back. If a step failed or
    /// got no answer, it is tried once more.
    async fn end(
        &self,
        id: &OperationId,
        steps: &[Box<dyn Step>],
        outcome: Outcome,
    ) -> Result<End, RunError> {
        let (outcome, first) = match outcome {
            Outcome::StillOpen { why, .. } => {
                let again = self.parts.runner.resume(id, steps, Resume::Undo).await?;
                (again, Some(why))
            }
            Outcome::Done(_) | Outcome::Undone { .. } => (outcome, None),
        };
        Ok(match outcome {
            Outcome::Done(made) => {
                let point = made.get(steps::TAKE_THE_POINT).and_then(Value::as_str);
                let point = PointId::new(point.unwrap_or_default());
                End::Point(point.map_err(|error| damaged(id, error))?)
            }
            Outcome::Undone { why } => {
                let why = first.or(why).map(|why| why.to_string());
                let why = why.unwrap_or_else(|| "it was cut off".to_owned());
                End::Nothing { why }
            }
            Outcome::StillOpen { step, why } => End::NotOver { step, why },
        })
    }

    /// The name of the copy that the tests of this update use now.
    async fn newest_copy(&self, update: &UpdateId) -> Result<String, LedgerError> {
        let all = self.parts.ledger.updates().await?;
        let row = all.iter().find(|row| row.id == *update);
        Ok(copy_name(update, row.map_or(0, |row| row.later_copies)))
    }

    /// The points of all operations of this kind that are about this, and how each operation stands.
    async fn points_for(
        &self,
        kind: &str,
        is_meant: impl Fn(&str) -> bool,
    ) -> Result<Vec<(PointId, OperationState)>, NotFound> {
        let mut found = Vec::new();
        for point in self.parts.points.list(&Which::AllOurs).await? {
            let Some(tag) = point.tag else { continue };
            let operation = self.parts.ledger.operation(&tag.operation).await?;
            if let Some(operation) = operation
                && operation.kind == kind
                && operation.input.as_str().is_some_and(&is_meant)
            {
                found.push((point.id, operation.state));
            }
        }
        Ok(found)
    }

    /// Only an operation that is done has waited until its point was ready.
    async fn complete_point(&self, kind: &str, about: &str) -> Result<Option<PointId>, NotFound> {
        let points = self.points_for(kind, |one| one == about).await?;
        let mut done = points
            .into_iter()
            .filter(|(_, state)| *state == OperationState::Done);
        Ok(done.next().map(|(point, _)| point))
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
        let point = self.point_of(update).await?;
        let copy = copy_for(update, app, serves, point);
        self.world_with(update, copy, Some(Gate::Closed)).await
    }

    /// As `world`, from this school in place of the live data: the one that a release was made with. Nobody has ever
    /// paused it, so its gate is open, and nobody asks. The point stays when the world goes.
    pub async fn world_of_a_school(
        &self,
        update: &UpdateId,
        app: &PointId,
        serves: &Serves,
        school: &PointId,
    ) -> Result<TestWorld, WorldFailed> {
        let copy = copy_for(update, app, serves, school.clone());
        self.world_with(update, copy, None).await
    }

    /// As `world`, with this app in a second machine on the same database.
    pub async fn world_beside(
        &self,
        update: &UpdateId,
        app: &PointId,
        serves: &Serves,
        beside: SecondApp,
    ) -> Result<TestWorld, WorldFailed> {
        let point = self.point_of(update).await?;
        let copy = WorldCopy {
            beside: Some(beside),
            ..copy_for(update, app, serves, point)
        };
        self.world_with(update, copy, Some(Gate::Closed)).await
    }

    async fn point_of(&self, update: &UpdateId) -> Result<PointId, WorldFailed> {
        let newest = self.newest_copy(update).await?;
        let point = self.complete_point(KIND, &newest).await?;
        point.ok_or(WorldFailed::NoPoint)
    }

    /// `gate`: how it has to be when the world begins.
    async fn world_with(
        &self,
        update: &UpdateId,
        copy: WorldCopy,
        gate: Option<Gate>,
    ) -> Result<TestWorld, WorldFailed> {
        // Asked first: without an answer, nobody could say that the new one is another one.
        let live = self.parts.database.machine().await?;
        let world = self.parts.fleet.copy_world(&copy).await?;
        if world.database == live {
            // Removing this world would remove the live database.
            return Err(WorldFailed::NotACopy);
        }
        lock(&self.worlds).insert(world.id.clone(), update.clone());
        if let Err(error) = self.connect(&world, gate).await {
            // If this fails too, `clear` finds the world.
            let _ = self.drop_world(&world.id).await;
            return Err(error);
        }
        Ok(world)
    }

    async fn connect(&self, world: &TestWorld, gate: Option<Gate>) -> Result<(), WorldFailed> {
        let id = World::Test(world.id.clone());
        self.parts.connections.connect(&id, &world.database).await?;
        let Some(expected) = gate else {
            return Ok(());
        };
        if self.parts.release.gate(&id).await? != expected {
            return Err(WorldFailed::NotPaused);
        }
        Ok(())
    }

    /// Before the next version is tested, its worlds start fresh. Repeating it does no harm.
    pub async fn drop_world(&self, world: &TestWorldId) -> Result<(), WorldFailed> {
        self.disconnect(world).await?;
        self.parts
            .fleet
            .retire(&Retire::World(world.clone()))
            .await?;
        Ok(())
    }

    async fn disconnect(&self, world: &TestWorldId) -> Result<(), StoreError> {
        let id = World::Test(world.clone());
        self.parts.connections.disconnect(&id).await?;
        lock(&self.worlds).remove(world);
        Ok(())
    }

    /// Everything of the update's copy is gone: each world, also a half-made one, and the point. For
    /// the end of an update, also one that was called off. Call `recover` first if something was cut
    /// off. Repeating it does no harm.
    pub async fn clear(&self, update: &UpdateId) -> Result<(), WorldFailed> {
        let its: Vec<_> = lock(&self.worlds)
            .iter()
            .filter(|(_, made_for)| *made_for == update)
            .map(|(world, _)| world.clone())
            .collect();
        for world in &its {
            self.disconnect(world).await?;
        }
        let worlds = Retire::Worlds(MadeFor::Update(update.clone()));
        self.parts.fleet.retire(&worlds).await?;
        for (point, _) in self.points_for(KIND, |one| is_copy_of(one, update)).await? {
            self.parts.points.remove(&point).await?;
        }
        Ok(())
    }

    /// The copies before the newest one are gone, once that one is there. Repeating it does no harm.
    pub async fn drop_older(&self, update: &UpdateId) -> Result<(), WorldFailed> {
        let newest = self.newest_copy(update).await?;
        if self.complete_point(KIND, &newest).await?.is_none() {
            return Ok(());
        }
        let is_older = |one: &str| is_copy_of(one, update) && one != newest;
        for (point, _) in self.points_for(KIND, is_older).await? {
            self.parts.points.remove(&point).await?;
        }
        Ok(())
    }

    /// The test school of a release that never got a base is gone. With a base, `Retire::Release` removes
    /// it, and this does nothing. For the end of an update that was called off. Call `recover` first.
    /// Repeating it does no harm.
    pub async fn drop_school(&self, release: &ReleaseId) -> Result<(), WorldFailed> {
        if self.parts.ledger.base(release).await?.is_some() {
            return Ok(());
        }
        for (point, _) in self
            .points_for(SCHOOL, |one| one == release.as_str())
            .await?
        {
            self.parts.points.remove(&point).await?;
        }
        Ok(())
    }

    /// The clean point of this release's test school, for `Fleet::build_base`. It is made once: if
    /// the release has a base, it is the one in there, and otherwise the one that was made before.
    pub async fn school(
        &self,
        release: &ReleaseId,
        operation: &OperationId,
    ) -> Result<PointId, SchoolFailed> {
        let parts = &self.parts;
        if let Some(base) = parts.ledger.base(release).await? {
            return Ok(base.school);
        }
        let _making = self.making.take().ok_or(SchoolFailed::Busy)?;
        let open = parts.ledger.open_operations().await?;
        let is_its =
            |one: &Operation| one.kind == SCHOOL && one.input.as_str() == Some(release.as_str());
        if open.iter().any(is_its) {
            return Err(SchoolFailed::Busy);
        }
        if let Some(point) = self.complete_point(SCHOOL, release.as_str()).await? {
            return Ok(point);
        }
        let new = NewOperation {
            id: operation.clone(),
            kind: SCHOOL.to_owned(),
            input: Value::String(release.as_str().to_owned()),
        };
        let steps = steps::school(parts, release);
        let outcome = parts.runner.start(new, &steps).await?;
        match self.end(operation, &steps, outcome).await? {
            End::Point(point) => Ok(point),
            End::Nothing { why } => Err(SchoolFailed::NotMade { why }),
            End::NotOver { why, .. } => Err(SchoolFailed::NotOver { why }),
        }
    }
}

/// What the operation of a copy is about. The first one has the name of the update alone, as before there were more.
fn copy_name(update: &UpdateId, later_copies: u8) -> String {
    match later_copies {
        0 => update.as_str().to_owned(),
        later => format!("{update}{LATER}{}", later + 1),
    }
}

/// It can stand in no ID.
const LATER: &str = " copy ";

fn is_copy_of(name: &str, update: &UpdateId) -> bool {
    let of = name.split_once(LATER).map_or(name, |(of, _)| of);
    of == update.as_str()
}

/// How an operation of this module ended.
enum End {
    Point(PointId),
    Nothing { why: String },
    NotOver { step: String, why: StepError },
}

enum NotFound {
    Points(PlatformError),
    Ledger(LedgerError),
}

impl From<PlatformError> for NotFound {
    fn from(error: PlatformError) -> Self {
        Self::Points(error)
    }
}

impl From<LedgerError> for NotFound {
    fn from(error: LedgerError) -> Self {
        Self::Ledger(error)
    }
}

impl From<NotFound> for WorldFailed {
    fn from(error: NotFound) -> Self {
        match error {
            NotFound::Points(error) => error.into(),
            NotFound::Ledger(error) => error.into(),
        }
    }
}

impl From<NotFound> for SchoolFailed {
    fn from(error: NotFound) -> Self {
        match error {
            NotFound::Points(error) => error.into(),
            NotFound::Ledger(error) => error.into(),
        }
    }
}

/// Only for a few lines without an `await`.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The release that the plan of a school or of the first database is about.
fn named(operation: &Operation) -> Result<ReleaseId, LedgerError> {
    let name = operation.input.as_str().unwrap_or_default();
    ReleaseId::new(name).map_err(|error| damaged(&operation.id, error))
}

fn damaged(operation: &OperationId, why: impl std::fmt::Display) -> LedgerError {
    let why = format!("the operation {operation}: {why}");
    LedgerError::Damaged { why }
}

/// `None`: the limit was over first, and the work was dropped where it was.
pub(super) async fn before<T>(
    limit: impl Future<Output = ()>,
    work: impl Future<Output = T>,
) -> Option<T> {
    let (mut limit, mut work) = (pin!(limit), pin!(work));
    poll_fn(|context| {
        if let Poll::Ready(done) = work.as_mut().poll(context) {
            return Poll::Ready(Some(done));
        }
        limit.as_mut().poll(context).map(|()| None)
    })
    .await
}

/// Removes every machine, disk and network that carries this tag, in this order. No point.
async fn remove_made_by(
    tag: &Tag,
    machines: &dyn Machines,
    disks: &dyn Disks,
    networks: &dyn Networks,
) -> Result<(), StepError> {
    let its = Which::MadeBy(tag.clone());
    for machine in machines.list(&its).await? {
        machines.remove(&machine.id).await?;
    }
    for disk in disks.list(&its).await? {
        disks.remove(&disk.id).await?;
    }
    for network in networks.list(&its).await? {
        networks.remove(&network.id).await?;
    }
    Ok(())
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

/// One app, made for this update, so that `clear` finds it.
fn copy_for(update: &UpdateId, app: &PointId, serves: &Serves, database: PointId) -> WorldCopy {
    WorldCopy {
        beside: None,
        made_for: MadeFor::Update(update.clone()),
        app: app.clone(),
        serves: serves.clone(),
        database,
    }
}
