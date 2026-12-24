//! The pause, and the point that is taken in it.

use crate::outside::Going;
use crate::stage::{Stage, serves, the_update};
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::{DataError, Gate, ReleaseState};
use yours_core::serves::World;
use yours_testkit::build::{operation, update};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::copy::{CopyFailed, Recovered, Taken, WorldFailed};
use yours_updates::switch;

fn position(calls: &[String], name: &str) -> usize {
    let found = calls.iter().position(|call| call == name);
    found.unwrap_or_else(|| panic!("no {name:?} in {calls:?}"))
}

#[test]
fn a_copy_holds_every_save_from_before_the_pause_and_none_from_after() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let point = stage.takes(&program);
    stage.check(&program);
    stage.check_point(&point);
    let calls = program.places.calls();
    let order = [
        "the pause begins",
        "hold saves",
        "pause saves",
        "take a point",
        "point is ready",
        "let saves in",
        "let saves go",
    ];
    for two in order.windows(2) {
        assert!(
            position(&calls, two[0]) < position(&calls, two[1]),
            "{calls:?}"
        );
    }
}

#[test]
fn nobody_can_save_while_the_point_is_not_ready() {
    let mut paused = 0;
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.start(Places::ending_at(place));
        drop(Going::new(program.copier.take(&the_update(), &operation("copy-1"))).go_on());
        if program.places.passed() < place {
            break;
        }
        let calls = program.places.calls();
        if calls.contains(&"take a point".into()) && !calls.contains(&"let saves in".into()) {
            assert_eq!(stage.save("meanwhile"), Err(DataError::GateClosed));
            assert!(program.pages.gate.holds_saves(), "nobody lets it wait");
            paused += 1;
        }
    }
    assert!(paused > 0);
}

/// People wait 5 seconds at most, whatever does not answer. Saving goes on before anything is
/// cleared up.
#[test]
fn a_pause_that_takes_too_long_is_given_up() {
    let calls = [
        "hold saves",
        "pause saves",
        "take a point",
        "point is ready",
    ];
    for name in calls {
        for when in [Hangs::Before, Hangs::After] {
            let stage = Stage::new();
            let program = stage.start(Places::hanging_at(name, when));
            let (update, id) = (the_update(), operation("copy-1"));
            let taken = Going::new(program.copier.take(&update, &id)).go_on();
            let taken = taken.expect("people wait for ever");
            assert!(
                matches!(taken, Ok(Taken::GivenUp { .. })),
                "{name}, {when:?}: {taken:?}"
            );
            assert!(program.places.is_hanging());
            stage.check(&program);
            assert_eq!(stage.left(), [].into(), "{name}, {when:?}");
            let calls = program.places.calls();
            if let Some(removal) = calls.iter().position(|call| call == "remove a point") {
                assert!(position(&calls, "let saves in") < removal, "{calls:?}");
            }
            // The next one is a new one.
            let program = stage.start(Places::default());
            let taken = run(program.copier.take(&the_update(), &operation("copy-2")));
            assert!(matches!(taken, Ok(Taken::Point(_))), "{taken:?}");
            assert_eq!(stage.copies(), 1);
        }
    }
}

/// It began before the copy. The database is paused only when it is done, or when its short time is
/// over.
#[test]
fn a_running_save_can_finish_before_the_database_is_paused() {
    for takes_too_long in [false, true] {
        let stage = Stage::new();
        let program = stage.start(Places::default());
        let gate = &program.pages.gate;
        let running = run(gate.save());
        let (update, id) = (the_update(), operation("copy-1"));
        let mut taking = Going::new(program.copier.take(&update, &id));
        assert!(taking.go_on().is_none(), "nobody waited for it");
        assert_eq!(stage.gate(), Gate::Open);
        let running = if takes_too_long {
            gate.hold_takes_too_long();
            Some(running)
        } else {
            stage.save("running").unwrap();
            drop(running);
            None
        };
        let Some(Ok(Taken::Point(point))) = taking.go_on() else {
            panic!("no copy, takes too long: {takes_too_long}");
        };
        drop(taking);
        assert!(running.is_none_or(|save| !save.was_ended()));
        stage.check(&program);
        stage.check_point(&point);
    }
}

/// The router gives them back after a while. The other order would send them to a database that
/// refuses them.
#[test]
fn saves_stay_held_until_the_database_takes_them_again() {
    let stage = Stage::new();
    // Once at the end of the copy, once on the way back, and once more.
    for _ in 0..3 {
        stage.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    }
    let program = stage.start(Places::default());
    let taken = run(program.copier.take(&the_update(), &operation("copy-1")));
    assert!(matches!(taken, Ok(Taken::NotOver { .. })), "{taken:?}");
    assert_eq!(stage.gate(), Gate::Closed);
    assert!(program.pages.gate.holds_saves());
    // Also without a restart.
    assert_eq!(run(program.copier.recover()), Ok(Recovered::Ended));
    stage.check(&program);
    assert_eq!(stage.left(), [].into());
}

#[test]
fn a_failure_ends_the_pause() {
    use LiveFault::{Fails, Late, Lost, LostButDone};
    type Plan = Box<dyn Fn(&Stage)>;
    let mut plans: Vec<(Plan, String)> = Vec::new();
    for call in [LiveCall::CloseGate, LiveCall::OpenGate] {
        for fault in [Fails, Lost, LostButDone, Late] {
            let plan = move |stage: &Stage| stage.live.faults.next(call, fault);
            plans.push((Box::new(plan), format!("{call:?} {fault:?}")));
        }
    }
    let faults = [
        PlatformFault::NotNow,
        PlatformFault::Full,
        PlatformFault::Lost,
        PlatformFault::LostButDone,
    ];
    for call in [PlatformCall::Capture, PlatformCall::PointReady] {
        for fault in faults {
            let plan = move |stage: &Stage| stage.platform.faults.next(call, fault);
            plans.push((Box::new(plan), format!("{call:?} {fault:?}")));
        }
    }
    for (plan, name) in plans {
        eprintln!("{name}");
        let stage = Stage::new();
        plan(&stage);
        let mut program = stage.start(Places::default());
        let taken = run(program.copier.take(&the_update(), &operation("copy-1"))).unwrap();
        if matches!(taken, Taken::NotOver { .. }) {
            program = stage.repair();
        }
        stage.check(&program);
        match taken {
            Taken::Point(point) => stage.check_point(&point),
            Taken::GivenUp { .. } => assert_eq!(stage.left(), [].into()),
            Taken::NotOver { .. } => assert!(stage.copies() <= 1),
        }
    }
}

/// The point can't be removed. That is no reason to keep people waiting.
#[test]
fn clearing_up_that_fails_keeps_nobody_waiting() {
    let stage = Stage::new();
    for _ in 0..20 {
        let fault = PlatformFault::NotNow;
        stage.platform.faults.next(PlatformCall::RemovePoint, fault);
    }
    let program = stage.start(Places::hanging_at("point is ready", Hangs::After));
    let taken = run(program.copier.take(&the_update(), &operation("copy-1")));
    assert!(matches!(taken, Ok(Taken::NotOver { .. })), "{taken:?}");
    assert_eq!(stage.gate(), Gate::Open);
    let program = stage.start(Places::default());
    let _ = run(program.copier.recover());
    // The point is still there, but nobody knows what is in it.
    assert_eq!(stage.copies(), 1);
    let world = run(program.copier.world(&the_update(), &stage.app, &serves()));
    assert_eq!(world, Err(WorldFailed::NoPoint));
    assert_eq!(stage.gate(), Gate::Open);
    while stage.platform.faults.left() > 0 {
        let nothing = yours_testkit::build::point("no-point");
        drop(run(yours_core::ports::platform::Points::remove(
            &*stage.platform,
            &nothing,
        )));
    }
    let program = stage.repair();
    stage.check(&program);
    assert_eq!(stage.left(), [].into());
}

#[test]
fn an_end_at_any_place_ends_the_pause_and_leaves_one_point_or_none() {
    let (mut kept, mut gone) = (0, 0);
    for first in 1.. {
        let mut is_over = false;
        // 0: the repair is not cut off.
        for second in 0.. {
            let stage = Stage::new();
            let program = stage.start(Places::ending_at(first));
            drop(Going::new(program.copier.take(&the_update(), &operation("copy-1"))).go_on());
            if program.places.passed() < first {
                is_over = true;
                break;
            }
            let mut passed = 0;
            if second > 0 {
                let program = stage.start(Places::ending_at(second));
                drop(Going::new(program.copier.recover()).go_on());
                passed = program.places.passed();
            }
            let program = stage.repair();
            stage.check(&program);
            let copies = stage.copies();
            if copies == 0 {
                gone += 1;
                assert_eq!(stage.left(), [].into());
            } else {
                kept += 1;
            }
            // Whoever goes on with the update asks again, and gets the one that is there.
            let taken = run(program.copier.take(&the_update(), &operation("copy-2")));
            let Ok(Taken::Point(point)) = taken else {
                panic!("{taken:?}");
            };
            assert_eq!(stage.copies(), 1);
            if copies == 1 {
                stage.check_point(&point);
                assert!(!program.places.calls().contains(&"pause saves".into()));
            }
            if passed < second {
                break;
            }
        }
        if is_over {
            break;
        }
    }
    assert!(kept > 0 && gone > 0, "{kept} kept, {gone} gone");
}

#[test]
fn an_update_has_one_point_and_another_update_gets_its_own() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let point = stage.takes(&program);
    let again = run(program.copier.take(&the_update(), &operation("copy-2")));
    assert_eq!(again, Ok(Taken::Point(point.clone())));
    let paused = program
        .places
        .calls()
        .iter()
        .filter(|call| *call == "pause saves")
        .count();
    assert_eq!(paused, 1, "people waited twice");
    let other = run(program
        .copier
        .take(&update("update-2"), &operation("copy-3")));
    let Ok(Taken::Point(other)) = other else {
        panic!("{other:?}");
    };
    assert_ne!(other, point);
}

/// The database has one gate, and it may belong to a switch.
#[test]
fn the_pause_of_a_switch_is_left_alone() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let take = || run(program.copier.take(&the_update(), &operation("copy-1")));

    // In this program.
    let switching = program.one_pause.take().unwrap();
    assert_eq!(take(), Err(CopyFailed::Paused));
    drop(switching);

    // Cut off before a restart: everybody waits for the way back or forward.
    let plan = stage.is_open("the-switch", switch::KIND);
    run(stage.live.close_gate(&World::Live)).unwrap();
    assert_eq!(take(), Err(CopyFailed::Paused));
    assert_eq!(run(program.copier.recover()), Ok(Recovered::Nothing));
    assert_eq!(stage.gate(), Gate::Closed, "it opens the gate of a switch");
    assert_eq!(run(stage.ledger.open_operations()), Ok(vec![plan]));
    assert_eq!(stage.left(), [].into());
    let calls = program.places.calls();
    for call in ["hold saves", "let saves go"] {
        assert!(!calls.contains(&call.into()), "{calls:?}");
    }
}

/// Wherever it is cut off: as long as its operation is open, nobody else may pause.
#[test]
fn a_copy_that_was_cut_off_is_ended_before_the_next_one() {
    let mut refused = 0;
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.start(Places::ending_at(place));
        let (update, id) = (the_update(), operation("copy-1"));
        let mut taking = Going::new(program.copier.take(&update, &id));
        assert!(taking.go_on().is_none_or(|end| end.is_err()) || program.places.passed() < place);
        if program.places.passed() < place {
            break;
        }
        let is_open = !run(stage.ledger.open_operations()).unwrap().is_empty();
        let next = stage.start(Places::default());
        let taken = run(next.copier.take(&update, &operation("copy-2")));
        assert_eq!(taken == Err(CopyFailed::Paused), is_open, "{taken:?}");
        refused += usize::from(is_open);
    }
    assert!(refused > 0);
}

#[test]
fn a_running_copy_keeps_the_pause_for_itself() {
    let mut checked = 0;
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.start(Places::ending_at(place));
        let (update, id) = (the_update(), operation("copy-1"));
        let mut taking = Going::new(program.copier.take(&update, &id));
        let is_waiting = taking.go_on().is_none();
        if program.places.passed() < place {
            break;
        }
        if is_waiting && stage.gate() == Gate::Closed {
            assert!(program.one_pause.take().is_none(), "a switch could begin");
            checked += 1;
        }
        drop(taking);
        assert!(program.one_pause.take().is_some());
    }
    assert!(checked > 0);
}

#[test]
fn a_start_without_a_copy_touches_nothing() {
    let stage = Stage::new();
    let other = stage.is_open("somebody-elses", "fleet/make");
    let program = stage.start(Places::default());
    assert_eq!(run(program.copier.recover()), Ok(Recovered::Nothing));
    assert_eq!(program.places.calls(), Vec::<String>::new());
    assert_eq!(run(stage.ledger.open_operations()), Ok(vec![other]));
}
