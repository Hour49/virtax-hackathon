//! The way back has no room for the live database, because the tests of wishes have taken it.

use crate::stage::{Stage, outcome};
use yours_core::ports::fleet::{Fleet, MadeFor, TestWorld, WorldCopy};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::Capacity;
use yours_core::serves::Serves;
use yours_testkit::build::{main_app, release, version};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::Places;
use yours_testkit::platform::{PlatformCall, PlatformFault, Server};
use yours_testkit::run;
use yours_updates::switch::Ended;

async fn test_of(stage: &Stage, wish: &str) -> TestWorld {
    let base = stage.ledger.base(&release("release-1")).await;
    let base = base.unwrap().unwrap();
    let serves = Serves::Shared {
        version: version(wish),
    };
    let copy = WorldCopy {
        made_for: MadeFor::Check(version(wish)),
        app: base.point,
        serves,
        database: base.school,
        beside: None,
    };
    stage.fleet.copy_world(&copy).await.unwrap()
}

/// Two wishes are tested, the new main app runs already, and from now on nothing more fits on the server. The next
/// switch fails at the change of the database, so it goes back.
fn with_two_tests() -> (Stage, [TestWorld; 2]) {
    let stage = Stage::new();
    let tests = run(async {
        let live = yours_core::serves::World::Live;
        let new = stage.fleet.lease(&live, &main_app("release-2")).await;
        new.unwrap().finish();
        [test_of(&stage, "one").await, test_of(&stage, "two").await]
    });
    let room = run(stage.platform.room()).unwrap();
    stage.platform.set_server(Server {
        total_bytes: room.total_bytes - room.left_bytes(),
        ..Server::default()
    });
    assert_eq!(run(stage.platform.room()).unwrap().left_bytes(), 0);
    let faults = &stage.live.faults;
    faults.next(LiveCall::Migrate, LiveFault::Fails);
    (stage, tests)
}

/// How many of these tests still have their world, after a switch that has gone back in one go.
fn left_after_the_way_back(stage: &Stage, tests: &[TestWorld]) -> usize {
    let machines = stage.machines();
    let program = stage.program(Places::default());
    let ended = outcome(Some(run(program.switcher.switch(&stage.order))));
    assert!(matches!(ended, Some(Ended::PutOff { .. })), "{ended:?}");
    assert!(!program.pages.gate.is_closed(), "everybody waits");
    assert_eq!(stage.times_back(), 1);
    assert_eq!(stage.machines(), machines, "somebody's app is gone");
    let there = tests.iter().map(|test| stage.fleet.copy_of(&test.id));
    there.flatten().count()
}

/// Until the way back is over, nobody gets in, and a test can come again.
#[test]
fn a_way_back_without_room_takes_that_of_the_tests() {
    let (stage, tests) = with_two_tests();
    assert_eq!(left_after_the_way_back(&stage, &tests), 0);
}

/// The room of the other one is enough.
#[test]
fn a_test_that_can_not_be_removed_holds_up_nobody() {
    let (stage, tests) = with_two_tests();
    let faults = &stage.fleet.faults;
    faults.next(FleetCall::Retire, FleetFault::Lost);
    assert_eq!(left_after_the_way_back(&stage, &tests), 1);
}

/// They would have to begin again, and that would help nobody.
#[test]
fn a_way_back_with_room_leaves_the_tests_alone() {
    for fault in [None, Some(PlatformFault::NotNow), Some(PlatformFault::Lost)] {
        let (stage, tests) = with_two_tests();
        stage.platform.set_server(Server::default());
        if let Some(fault) = fault {
            // It is tried twice in one go.
            stage.platform.faults.next(PlatformCall::Fork, fault);
        }
        assert_eq!(left_after_the_way_back(&stage, &tests), 2, "{fault:?}");
    }
}
