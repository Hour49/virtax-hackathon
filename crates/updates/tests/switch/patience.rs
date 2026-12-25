//! What people wait for: nothing that can be done before their pages are held, and not for ever.

use crate::stage::{Going, Program, Stage};
use yours_core::ids::OperationId;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::live::{Gate, ReleaseState};
use yours_core::serves::World;
use yours_core::version::UpdateState;
use yours_testkit::build::{main_app, operation};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::switch::{Ended, Order, SwitchFailed};

fn position(calls: &[String], name: &str) -> usize {
    let found = calls.iter().position(|call| call == name);
    found.unwrap_or_else(|| panic!("no {name:?} in {calls:?}"))
}

/// Nothing was lost, so the same update can switch later, under another operation.
#[track_caller]
fn can_be_tried_again(stage: &Stage) {
    let record = stage.record();
    assert_eq!((record.state, record.switch), (UpdateState::Ready, None));
    let next: OperationId = operation("the-next-switch");
    let order = Order {
        operation: next.clone(),
        ..stage.order.clone()
    };
    let program = stage.program(Places::default());
    assert_eq!(run(program.switcher.switch(&order)), Ok(Ended::NewRelease));
    let live = run(stage.live.live(&World::Live)).unwrap();
    assert_eq!(live.last_switch, Some(next));
    assert_eq!(stage.record().state, UpdateState::Done);
}

fn is_let_in(stage: &Stage, program: &Program) {
    assert!(!program.pages.gate.is_closed(), "people wait");
    assert_eq!(run(stage.live.gate(&World::Live)), Ok(Gate::Open));
}

/// No room, an app that can't start, or no answer: the old release goes on, and nobody notices.
#[test]
fn without_a_new_main_app_no_page_is_held() {
    use FleetFault::{CannotStart, Full, Lost, StillStarting};
    for fault in [Full, CannotStart, StillStarting, Lost] {
        let stage = Stage::new();
        // It may try again, but not for ever.
        for _ in 0..20 {
            stage.fleet.faults.next(FleetCall::Lease, fault);
        }
        let program = stage.program(Places::default());
        let refused = run(program.switcher.switch(&stage.order));
        assert!(
            matches!(refused, Err(SwitchFailed::NoNewApp(_))),
            "{fault:?}: {refused:?}"
        );
        let calls = program.places.calls();
        assert!(calls.iter().all(|call| call == "lease"), "{calls:?}");
        assert!(!stage.check(&program));
        while stage.fleet.faults.left() > 0 {
            let main = main_app("release-2");
            drop(run(stage.fleet.lease(&World::Live, &main)));
        }
        can_be_tried_again(&stage);
    }
}

/// The program ends right after the switch, and then the server has no room for a while. People see the
/// page that says so, and not a gate that stays closed.
#[test]
fn after_the_switch_nobody_waits_for_an_app() {
    let mut switched = 0;
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.program(Places::ending_at(place));
        drop(Going::new(program.switcher.switch(&stage.order)).go_on());
        if program.places.passed() < place {
            break;
        }
        if stage.is_switched() {
            for _ in 0..20 {
                stage.fleet.faults.next(FleetCall::Lease, FleetFault::Full);
            }
            let program = stage.restart(Places::default());
            let ended = run(program.switcher.recover());
            assert!(matches!(ended, Ok(None | Some(Ended::NewRelease))));
            assert!(stage.check(&program));
            switched += 1;
        }
    }
    assert!(switched > 0);
}

/// Whichever call it is that does not answer. The live system is as it was, and nothing had to go back.
#[test]
fn a_point_that_takes_too_long_is_given_up() {
    for name in ["stand still", "take a point", "point is ready"] {
        for when in [Hangs::Before, Hangs::After] {
            let stage = Stage::new();
            let program = stage.program(Places::hanging_at(name, when));
            let ended = Going::new(program.switcher.switch(&stage.order)).go_on();
            let ended = ended.expect("people wait for ever");
            assert!(
                matches!(ended, Ok(Ended::PutOff { .. })),
                "{name}, {when:?}: {ended:?}"
            );
            assert!(program.places.is_hanging());
            assert!(!stage.check(&program));
            assert_eq!(stage.times_back(), 0);
            assert!(!program.places.calls().contains(&"migrate".to_owned()));
            can_be_tried_again(&stage);
        }
    }
}

/// A version whose saves hang can use up its own time, but not that of the point.
#[test]
fn the_time_begins_when_the_saves_are_over() {
    let stage = Stage::new();
    let program = stage.program(Places::default());
    let slow = run(program.pages.gate.save());
    let mut switch = Going::new(program.switcher.switch(&stage.order));
    assert!(switch.go_on().is_none());
    let begun = |program: &Program| {
        program
            .places
            .calls()
            .contains(&"the time begins".to_owned())
    };
    assert!(!begun(&program));
    drop(slow);
    assert_eq!(switch.go_on(), Some(Ok(Ended::NewRelease)));
    assert!(begun(&program));
}

/// Half of the changes can be in the database then. Only their own answer says how it goes on.
#[test]
fn the_time_does_not_cut_off_a_change_of_the_database() {
    let stage = Stage::new();
    let program = stage.program(Places::hanging_at("migrate", Hangs::After));
    let mut switch = Going::new(program.switcher.switch(&stage.order));
    assert!(switch.go_on().is_none());
    assert!(program.places.is_hanging());
    assert!(program.pages.gate.is_closed());
    drop(switch);
    assert!(!stage.check(&stage.repair()));
}

/// A platform that is slow with a point can be slow to remove it too.
#[test]
fn on_the_way_back_people_are_let_in_before_the_point_goes() {
    let slow_point = |stage: &Stage| {
        let (call, fault) = (PlatformCall::PointReady, PlatformFault::NotNow);
        stage.platform.faults.next(call, fault);
    };
    let no_switch = |stage: &Stage| stage.live.faults.next(LiveCall::Switch, LiveFault::Fails);
    for (fails, goes_back) in [
        (&slow_point as &dyn Fn(&Stage), 0),
        (&no_switch as &dyn Fn(&Stage), 1),
    ] {
        let stage = Stage::new();
        fails(&stage);
        let program = stage.program(Places::hanging_at("remove the point", Hangs::Before));
        let mut switch = Going::new(program.switcher.switch(&stage.order));
        assert!(switch.go_on().is_none(), "it does not remove the point");
        is_let_in(&stage, &program);
        assert_eq!(stage.times_back(), goes_back);
        let calls = program.places.calls();
        assert!(position(&calls, "let saves in") < position(&calls, "let pages in"));
        drop(switch);
        assert!(!stage.check(&stage.repair()));
    }
}

/// A platform that is slow with a point is slow on the way back too, so that fails twice and has to be ended by
/// `recover`. The same program still knows that only the point was slow. Otherwise the update would stop, and
/// every version of it would have to be built again.
#[test]
fn a_way_back_that_fails_too_does_not_stop_an_update_whose_point_was_slow() {
    let the_point = |stage: &Stage| {
        let (call, fault) = (PlatformCall::RemovePoint, PlatformFault::Lost);
        stage.platform.faults.next(call, fault);
    };
    let the_gate = |stage: &Stage| stage.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    for fails in [&the_point as &dyn Fn(&Stage), &the_gate] {
        for restarts in [false, true] {
            let stage = Stage::new();
            fails(&stage);
            fails(&stage);
            let program = stage.program(Places::hanging_at("point is ready", Hangs::Before));
            let ended = Going::new(program.switcher.switch(&stage.order)).go_on();
            let ended = ended.expect("people wait for ever");
            assert!(matches!(ended, Ok(Ended::NotOver { .. })), "{ended:?}");
            if restarts {
                // Nobody knows any more why it did not happen, as after every crash.
                assert!(!stage.check(&stage.repair()));
                assert_eq!(stage.record().state, UpdateState::Stopped);
                continue;
            }
            let ended = run(program.switcher.recover());
            assert!(matches!(ended, Ok(Some(Ended::PutOff { .. }))), "{ended:?}");
            assert!(!stage.check(&program));
            can_be_tried_again(&stage);
        }
    }
}
