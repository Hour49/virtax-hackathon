//! Test worlds from the point: apart from the live one, fresh each time, and gone in the end.

use crate::outside::{Going, Strange};
use crate::stage::{Program, Stage, serves, the_update};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::live::{Gate, ReleaseState};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Machines, Phase};
use yours_core::serves::World;
use yours_testkit::build::{operation, update};
use yours_testkit::connections::{ConnectionsCall, ConnectionsFault};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::copy::WorldFailed;

fn world(stage: &Stage, program: &Program) -> Result<TestWorld, WorldFailed> {
    run(program.copier.world(&the_update(), &stage.app, &serves()))
}

fn with_point() -> (Stage, Program) {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    stage.takes(&program);
    (stage, program)
}

#[test]
fn a_world_has_the_data_of_the_pause_and_starts_paused() {
    let (stage, program) = with_point();
    stage.save("after").unwrap();
    let made = world(&stage, &program).unwrap();
    let test = World::Test(made.id.clone());
    assert!(stage.has(&test, "kept"));
    assert!(!stage.has(&test, "after"));
    assert_eq!(run(stage.live.gate(&test)), Ok(Gate::Closed));
    assert_eq!(program.connections.to(&test), Some(made.database));
}

/// The old connections of the copy hold their locks and think that they are live.
#[test]
fn the_old_connections_end_before_anything_is_asked() {
    let (stage, program) = with_point();
    let before = program.places.calls().len();
    world(&stage, &program).unwrap();
    let calls = program.places.calls().split_off(before);
    let place = |name: &str| calls.iter().position(|call| call == name);
    let connected = place("connect").unwrap();
    assert!(place("copy a world").unwrap() < connected);
    for question in ["gate", "live", "pause saves", "let saves in"] {
        assert!(place(question).is_none_or(|at| connected < at), "{calls:?}");
    }
}

#[test]
fn a_world_and_the_live_one_never_meet() {
    let (stage, program) = with_point();
    let live = run(stage.database.machine()).unwrap();
    let first = world(&stage, &program).unwrap();
    let second = world(&stage, &program).unwrap();
    assert!(first.database != live && second.database != live);
    assert_ne!(first.database, second.database);
    let [first, second] = [first, second].map(|made| World::Test(made.id));
    run(stage.live.open_gate(&first)).unwrap();
    stage.save_in(&first, "only-here").unwrap();
    assert!(!stage.has(&World::Live, "only-here"));
    assert!(!stage.has(&second, "only-here"), "it is not fresh");
    // The live one is still connected to its own machine, and was never paused again.
    assert_eq!(program.connections.to(&World::Live), Some(live));
    let calls = program.places.calls();
    assert_eq!(
        calls.iter().filter(|call| *call == "pause saves").count(),
        1
    );
    stage.check(&program);
}

/// Ending all connections of the live database would be bad enough. A test that saves there would be
/// worse.
#[test]
fn the_live_database_is_never_taken_for_a_copy() {
    let (stage, program) = with_point();
    *stage.strange.lock().unwrap() = Some(Strange::NamesTheLiveOne);
    let live = run(stage.database.machine()).unwrap();
    assert_eq!(world(&stage, &program), Err(WorldFailed::NotACopy));
    assert!(!program.places.calls().contains(&"connect".into()));
    assert_eq!(program.connections.to(&World::Live), Some(live.clone()));
    assert_eq!(run(stage.platform.phase(&live)), Ok(Phase::Running));
    stage.check(&program);
}

#[test]
fn a_world_that_fails_is_gone() {
    let (stage, program) = with_point();
    let before = stage.left();
    for is_strange in [false, true] {
        let strange = is_strange.then_some(Strange::IsOpen);
        *stage.strange.lock().unwrap() = strange;
        if !is_strange {
            let (call, fault) = (ConnectionsCall::Connect, ConnectionsFault::Fails);
            program.connections.faults.next(call, fault);
        }
        let failed = world(&stage, &program).unwrap_err();
        let is_open = failed == WorldFailed::NotPaused;
        assert_eq!(is_open, is_strange, "{failed:?}");
        assert_eq!(program.connections.faults.left(), 0);
        assert_eq!(stage.left(), before, "{strange:?}");
        assert_eq!(program.connections.count(), 1, "{strange:?}");
    }
    *stage.strange.lock().unwrap() = None;
    for fault in [FleetFault::Full, FleetFault::CannotStart, FleetFault::Lost] {
        stage.fleet.faults.next(FleetCall::CopyWorld, fault);
        assert!(matches!(
            world(&stage, &program),
            Err(WorldFailed::Fleet(_))
        ));
        assert_eq!(stage.left(), before, "{fault:?}");
    }
}

#[test]
fn an_update_without_a_point_gets_no_world() {
    let (stage, program) = with_point();
    let other = update("update-2");
    let none = run(program.copier.world(&other, &stage.app, &serves()));
    assert_eq!(none, Err(WorldFailed::NoPoint));
    let program = stage.start(Places::default());
    // After a restart, the point is found again.
    world(&stage, &program).unwrap();
}

#[test]
fn a_dropped_world_is_gone_and_the_others_stay() {
    let (stage, program) = with_point();
    let first = world(&stage, &program).unwrap();
    let before = stage.left();
    let second = world(&stage, &program).unwrap();
    for _ in 0..2 {
        run(program.copier.drop_world(&second.id)).unwrap();
        assert_eq!(stage.left(), before);
    }
    assert_eq!(program.connections.to(&World::Test(second.id)), None);
    let first_is = program.connections.to(&World::Test(first.id));
    assert_eq!(first_is, Some(first.database));
}

/// Cancelled or crashed, in this program or in the next one.
#[test]
fn an_end_at_any_place_leaves_nothing_after_clearing_up() {
    for restarts in [false, true] {
        for place in 1.. {
            let (stage, _) = with_point();
            let program = stage.start(Places::ending_at(place));
            let (id, serves) = (the_update(), serves());
            drop(Going::new(program.copier.world(&id, &stage.app, &serves)).go_on());
            if program.places.passed() < place {
                break;
            }
            // The clearing up is cut off as well, at a later place each time.
            for second in (1..).step_by(3) {
                let program = stage.start(Places::ending_at(second));
                drop(Going::new(program.copier.clear(&id)).go_on());
                if program.places.passed() < second || !restarts {
                    break;
                }
            }
            let program = stage.repair();
            run(program.copier.clear(&id)).unwrap();
            assert_eq!(stage.left(), [].into(), "place {place}");
            stage.check(&program);
        }
    }
}

/// The fleet itself is cut off after the first machine of a world. Nobody can name that world.
#[test]
fn a_half_made_world_goes_too() {
    let (stage, program) = with_point();
    stage
        .fleet
        .faults
        .next(FleetCall::CopyWorld, FleetFault::Crash);
    let (id, serves) = (the_update(), serves());
    let mut making = Going::new(program.copier.world(&id, &stage.app, &serves));
    assert!(making.go_on().is_none());
    drop(making);
    run(program.copier.clear(&id)).unwrap();
    assert_eq!(stage.left(), [].into());
}

#[test]
fn clearing_up_takes_what_belongs_to_this_update_only() {
    let (stage, program) = with_point();
    let mine = stage.left();
    let other = update("update-2");
    run(program.copier.take(&other, &operation("copy-2"))).unwrap();
    let theirs = run(program.copier.world(&other, &stage.app, &serves())).unwrap();
    world(&stage, &program).unwrap();
    world(&stage, &program).unwrap();
    for _ in 0..2 {
        run(program.copier.clear(&the_update())).unwrap();
    }
    assert!(stage.left().is_disjoint(&mine));
    let theirs_is = program.connections.to(&World::Test(theirs.id));
    assert_eq!(theirs_is, Some(theirs.database));
    assert_eq!(program.connections.count(), 2, "the live one and theirs");
    assert_eq!(world(&stage, &program), Err(WorldFailed::NoPoint));
    run(program.copier.clear(&other)).unwrap();
    assert_eq!(stage.left(), [].into());
    stage.check(&program);
}
