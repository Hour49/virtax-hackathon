//! Nobody has the database of a new test world before we connect it, and nobody keeps it after its machine is gone.

use super::code::{CODE, code_says};
use super::runs::{CHECK, Setup, check_says, honest, wish};
use super::support::{NOTHING, app};
use super::trouble::soon;
use crate::build::{End, NotYet};
use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::ids::FamilyId;
use yours_core::machine::Purpose;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{Gate, LiveStore, ReleaseState};
use yours_core::ports::versions::{CheckError, CheckRun, Checks};
use yours_core::serves::World;
use yours_testkit::connections::{ConnectionsCall, ConnectionsFault};
use yours_testkit::run;

/// A check and a change that both work at once: four runs, each in a world of its own.
fn story() -> Setup {
    let answers = vec![check_says(1, CHECK), code_says(1, CODE)];
    Setup::new(app(), answers, honest)
}

fn is_checked(end: &Result<End, NotYet>) {
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
}

/// It is our own trouble with a database, so no try is used.
fn has_to_wait(end: &Result<End, NotYet>) {
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");
    assert_eq!(end.as_ref().unwrap_err().kind(), "database: failed");
}

#[test]
fn each_run_has_the_one_database_that_is_connected() {
    let setup = story();
    for number in 1..=4 {
        setup.after_run(number, move |setup| {
            assert_eq!(setup.fakes.connections.count(), 1, "run {number}");
        });
    }
    is_checked(&setup.start());
    assert_eq!(setup.runs().len(), 4);
    assert_eq!(setup.fakes.connections.count(), 0);
}

/// `copy_world` must never answer with the machine of the live database. If it does, the live school is not touched.
#[test]
fn the_live_database_is_refused_and_nothing_is_written() {
    // The fakes give the same IDs each time, so this is the database of the first world.
    let twin = story();
    is_checked(&twin.start());
    let machines = run(twin.fakes.ledger.machines()).unwrap();
    let first = machines
        .iter()
        .find(|machine| machine.purpose == Purpose::Database);

    let setup = story();
    let (live, connections) = (&setup.fakes.live, &setup.fakes.connections);
    let database = first.unwrap().id.clone();
    connections.starts_with(World::Live, database.clone());
    run(live.close_gate(&World::Live)).unwrap();
    let people = run(live.everyone(&World::Live)).unwrap();
    has_to_wait(&setup.start());

    assert_eq!(setup.runs().len(), 0);
    assert_eq!(run(live.gate(&World::Live)), Ok(Gate::Closed));
    assert_eq!(run(live.everyone(&World::Live)), Ok(people));
    assert_eq!(connections.to(&World::Live), Some(database));
    assert_eq!(connections.count(), 1);
}

/// The machines go anyway, and the next try lets go of the same database before it does anything else.
#[test]
fn a_database_that_nobody_let_go_is_not_forgotten() {
    let setup = story();
    let faults = &setup.fakes.connections.faults;
    for _ in 0..2 {
        faults.next(ConnectionsCall::Disconnect, ConnectionsFault::Fails);
    }
    let builder = setup.builder();
    has_to_wait(&run(builder.start(wish())));
    assert_eq!((setup.runs().len(), faults.left()), (1, 1));
    assert_eq!(setup.fakes.left(), NOTHING);
    has_to_wait(&run(builder.go_on(&wish().version)));
    assert_eq!((setup.runs().len(), faults.left()), (1, 0));
    is_checked(&run(builder.go_on(&wish().version)));
    assert_eq!(setup.fakes.left(), NOTHING);
}

/// The first run never ends.
struct Hangs {
    checks: Arc<dyn Checks>,
    is_first: AtomicBool,
}

impl Checks for Hangs {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        family: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            if self.is_first.swap(false, Ordering::Relaxed) {
                pending::<()>().await;
            }
            self.checks.run(check, family, world).await
        })
    }
}

/// A panic or a stop ends the work on a wish in the middle of a run, and the program goes on.
#[test]
fn a_run_that_is_cut_off_leaves_no_database_connected() {
    let setup = story();
    let builder = setup.builder_over(Arc::new(Hangs {
        checks: setup.checks(),
        is_first: AtomicBool::new(true),
    }));
    assert_eq!(soon(builder.start(wish())), None);
    assert_eq!(setup.fakes.connections.count(), 1);
    is_checked(&run(builder.go_on(&wish().version)));
    assert_eq!(setup.fakes.connections.count(), 0);
    assert_eq!(setup.fakes.left(), NOTHING);
}
