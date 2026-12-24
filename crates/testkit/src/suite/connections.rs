//! The suite for `Connections`, together with the store that finds its databases through it.

use super::cases;
use crate::build::{
    Visitor, epoch, extra, operation, person, put, release, school_time, step, wish,
};
use serde_json::{Value, json};
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::class_app_v1::Read;
use yours_core::ids::{JobId, MachineId, TestWorldId};
use yours_core::ports::connections::Connections;
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, Job, LiveStore, ReleaseState, Session, StoreError,
    Switch, SwitchError,
};
use yours_core::secret::Secret;
use yours_core::serves::World;

/// What the real side tests on a real Postgres, with several connections at the same moment.
pub const NOT_PROVEN: [&str; 4] = [
    "a save that runs during a move is cut off, and nothing of it is saved",
    "a commit that is on its way during a move has an uncertain answer",
    "a call that waits for its turn during a move never reaches the earlier machine",
    "a move does not wait for the earlier machine",
];

/// The outside of the databases.
pub trait Outside: Send + Sync {
    /// What the memory of a point holds: a connection to this machine's database that nobody may
    /// use. It has begun to make "half-done" the live release, and keeps everyone else away from
    /// that row and from the gate.
    fn leave_a_connection<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), StoreError>;

    /// How many of those are left.
    fn old_ones<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, usize, StoreError>;

    /// Done when the store has no connection to this machine. An error if one stays.
    fn none_of_ours<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), StoreError>;
}

/// No world has a database yet.
pub struct Setup {
    pub connections: Arc<dyn Connections>,
    pub store: Arc<dyn LiveStore>,
    pub state: Arc<dyn ReleaseState>,
    pub outside: Arc<dyn Outside>,
    /// Each has a database with the invented school. The gate is open, and everyone is on the main
    /// app with epoch 1. In the first, "release-1" is live, in the second "release-2", and so on.
    pub machines: [MachineId; 3],
    /// There is no database in this one.
    pub empty: MachineId,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        a_world_has_no_database_at_first
        each_world_has_the_database_of_its_machine
        a_world_that_moves_gets_nothing_from_its_earlier_machine
        a_world_without_a_database_fails_and_the_others_go_on
        connecting_again_does_no_harm
        the_old_connections_end_with_what_they_had_begun
        the_machine_of_another_world_is_refused
        after_an_error_a_world_has_no_database
    }
}

fn test_world(id: &str) -> World {
    World::Test(TestWorldId::new(id).unwrap())
}

fn failed<T: std::fmt::Debug>(call: &str, answer: Result<T, impl Into<Failure>>) {
    match answer.map_err(Into::into) {
        Err(Failure(Some(StoreError::Failed { .. }))) => {}
        Err(Failure(why)) => panic!("{call}: {why:?} is not a clear failure"),
        Ok(answer) => panic!("{call} has an answer: {answer:?}"),
    }
}

/// `None`: the database refused it, so it has one.
struct Failure(Option<StoreError>);

impl From<StoreError> for Failure {
    fn from(error: StoreError) -> Self {
        Self(Some(error))
    }
}

macro_rules! failure_of {
    ($($error:ident),*) => {$(
        impl From<$error> for Failure {
            fn from(error: $error) -> Self {
                match error {
                    $error::Store(error) => Self(Some(error)),
                    _ => Self(None),
                }
            }
        }
    )*};
}
failure_of!(DataError, ChangeError, SwitchError);

impl Setup {
    /// Whose database the world has, by its live release.
    async fn has(&self, world: &World, number: usize) {
        let live = self.state.live(world).await.unwrap();
        assert_eq!(live.release, release(&format!("release-{number}")));
        assert_eq!(live.last_switch, None);
    }

    /// "pupil-1", after `use_the_wish`.
    fn visitor(world: &World) -> Visitor {
        Visitor::new("pupil-1")
            .on("steps", "family-steps", epoch(2))
            .in_world(world)
    }

    /// From now on, "pupil-1" can save small records in this world.
    async fn use_the_wish(&self, world: &World) {
        let (ana, change) = (person("pupil-1"), AccessChange::MoveTo(wish("steps")));
        let moved = self
            .store
            .change_access(world, &ana, &change, school_time());
        assert_eq!(moved.await.unwrap().epoch(), epoch(2));
    }

    async fn save(&self, world: &World, key: &str) {
        // A page of its own each time, so that it is no repeat.
        let mut who = Self::visitor(world).sends(key);
        who.release = self.state.live(world).await.unwrap().release;
        let write = put("family-steps", key, json!(1));
        let saved = self
            .store
            .save(&who.arrive(), step(1), &write, who.now)
            .await;
        saved.unwrap();
    }

    async fn saved(&self, world: &World, key: &str) -> bool {
        let extra = extra("family-steps", key);
        let found = self.store.record(world, &person("pupil-1"), &extra).await;
        found.unwrap().is_some()
    }

    /// Every call about this world fails, and says so.
    async fn has_no_database(&self, world: &World) {
        let (now, ana) = (school_time(), person("pupil-1"));
        let who = Self::visitor(world);
        let from = who.arrive();
        let read = Read::Extra(extra("family-steps", "a"));
        failed("read", self.store.read(&from, &read, now).await);
        let write = put("family-steps", "a", json!(1));
        failed("save", self.store.save(&from, step(1), &write, now).await);
        let record = extra("family-steps", "a");
        failed("record", self.store.record(world, &ana, &record).await);
        failed("access", self.store.access(world, &ana).await);
        failed("everyone", self.store.everyone(world).await);
        let change = AccessChange::MoveTo(wish("steps"));
        let changed = self.store.change_access(world, &ana, &change, now).await;
        failed("change access", changed);
        failed("live", self.state.live(world).await);
        failed("gate", self.state.gate(world).await);
        failed("close the gate", self.state.close_gate(world).await);
        failed("open the gate", self.state.open_gate(world).await);
        failed("migrate", self.state.migrate(world, &[]).await);
        let switch = Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: Vec::new(),
        };
        failed("switch", self.state.switch(world, &switch).await);
        if *world != World::Live {
            return;
        }
        let key = Secret::new("a-key".to_owned());
        let session = Session {
            key: key.clone(),
            person: ana,
            until: now.plus(60),
        };
        failed("add a session", self.store.add_session(&session).await);
        failed("session", self.store.session(&key, now).await.map(|_| ()));
        failed("end a session", self.store.end_session(&key).await);
        let job = Job {
            id: JobId::new("job-1").unwrap(),
            kind: "a-kind".to_owned(),
            input: Value::Null,
        };
        failed("add a job", self.store.add_job(&job).await);
        failed("waiting jobs", self.store.waiting_jobs().await);
        failed("finish a job", self.store.finish_job(&job.id).await);
    }
}

async fn a_world_has_no_database_at_first(setup: Setup) {
    setup.has_no_database(&World::Live).await;
    setup.has_no_database(&test_world("test-1")).await;
}

async fn each_world_has_the_database_of_its_machine(setup: Setup) {
    let worlds = [World::Live, test_world("test-1"), test_world("test-2")];
    for (world, machine) in worlds.iter().zip(&setup.machines) {
        setup.connections.connect(world, machine).await.unwrap();
    }
    for (world, number) in worlds.iter().zip(1..) {
        setup.has(world, number).await;
        setup.use_the_wish(world).await;
    }
    let [live, first, second] = &worlds;
    setup.save(first, "a").await;
    assert!(setup.saved(first, "a").await);
    assert!(!setup.saved(live, "a").await);
    assert!(!setup.saved(second, "a").await);
    setup.state.close_gate(second).await.unwrap();
    assert_eq!(setup.state.gate(live).await, Ok(Gate::Open));
    assert_eq!(setup.state.gate(first).await, Ok(Gate::Open));
}

async fn a_world_that_moves_gets_nothing_from_its_earlier_machine(setup: Setup) {
    let live = World::Live;
    let [first, second, _] = &setup.machines;
    setup.connections.connect(&live, first).await.unwrap();
    setup.use_the_wish(&live).await;
    setup.save(&live, "before").await;

    setup.connections.connect(&live, second).await.unwrap();
    setup.outside.none_of_ours(first).await.unwrap();
    setup.has(&live, 2).await;
    assert!(!setup.saved(&live, "before").await);
    setup.use_the_wish(&live).await;
    setup.save(&live, "after").await;
    assert!(setup.saved(&live, "after").await);

    // Back again: only what was saved there.
    setup.connections.connect(&live, first).await.unwrap();
    setup.outside.none_of_ours(second).await.unwrap();
    setup.has(&live, 1).await;
    assert!(setup.saved(&live, "before").await);
    assert!(!setup.saved(&live, "after").await);
}

async fn a_world_without_a_database_fails_and_the_others_go_on(setup: Setup) {
    let (live, test) = (World::Live, test_world("test-1"));
    let [first, second, _] = &setup.machines;
    for (gone, its, other, number) in [(&live, first, &test, 2), (&test, second, &live, 1)] {
        setup.connections.connect(&live, first).await.unwrap();
        setup.connections.connect(&test, second).await.unwrap();
        for _ in 0..2 {
            setup.connections.disconnect(gone).await.unwrap();
            setup.outside.none_of_ours(its).await.unwrap();
            setup.has_no_database(gone).await;
            setup.has(other, number).await;
        }
    }
    let never = test_world("never-there");
    setup.connections.disconnect(&never).await.unwrap();
    setup.has(&live, 1).await;
}

async fn connecting_again_does_no_harm(setup: Setup) {
    let live = World::Live;
    let [first, ..] = &setup.machines;
    setup.connections.connect(&live, first).await.unwrap();
    setup.use_the_wish(&live).await;
    setup.save(&live, "a").await;
    for key in ["b", "c"] {
        setup.connections.connect(&live, first).await.unwrap();
        setup.has(&live, 1).await;
        assert!(setup.saved(&live, "a").await);
        setup.save(&live, key).await;
        assert!(setup.saved(&live, key).await);
    }
}

async fn the_old_connections_end_with_what_they_had_begun(setup: Setup) {
    let test = test_world("test-1");
    let [first, second, _] = &setup.machines;
    setup.outside.leave_a_connection(second).await.unwrap();
    // Also when a connection is left behind in a machine that we are connected to.
    for _ in 0..2 {
        setup.outside.leave_a_connection(first).await.unwrap();
        assert_eq!(setup.outside.old_ones(first).await, Ok(1));

        setup.connections.connect(&test, first).await.unwrap();
        assert_eq!(setup.outside.old_ones(first).await, Ok(0));
        // Neither the change that had begun nor its locks.
        setup.has(&test, 1).await;
        setup.state.close_gate(&test).await.unwrap();
        setup.state.open_gate(&test).await.unwrap();
        // It is about this machine only.
        assert_eq!(setup.outside.old_ones(second).await, Ok(1));
    }
}

async fn the_machine_of_another_world_is_refused(setup: Setup) {
    let (live, test) = (World::Live, test_world("test-1"));
    let [first, second, _] = &setup.machines;
    setup.connections.connect(&live, first).await.unwrap();
    setup.connections.connect(&test, second).await.unwrap();
    setup.outside.leave_a_connection(first).await.unwrap();
    let refused = setup.connections.connect(&test, first).await;
    failed("connect", refused);
    // Nothing in it was touched.
    assert_eq!(setup.outside.old_ones(first).await, Ok(1));
    setup.has_no_database(&test).await;
    setup.connections.connect(&live, first).await.unwrap();
    setup.has(&live, 1).await;
}

async fn after_an_error_a_world_has_no_database(setup: Setup) {
    let (live, test) = (World::Live, test_world("test-1"));
    let [first, second, _] = &setup.machines;
    setup.connections.connect(&live, first).await.unwrap();
    setup.connections.connect(&test, second).await.unwrap();
    failed(
        "connect",
        setup.connections.connect(&live, &setup.empty).await,
    );
    setup.outside.none_of_ours(first).await.unwrap();
    setup.has_no_database(&live).await;
    setup.has(&test, 2).await;
    setup.connections.connect(&live, first).await.unwrap();
    setup.has(&live, 1).await;
}
