//! No save is lost, and none counts twice.
//!
//! What a held save becomes is the router's job (`apps/control/tests/router/gate.rs`). What it needs
//! from the switch is here: whoever is let in finds one release, with saving open.

use crate::stage::{Going, Stage};
use yours_core::access::Refusal;
use yours_core::ports::live::{DataError, Gate, ReleaseState, Saved};
use yours_core::serves::World;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::switch::Ended;

/// Both ways in which a switch can end.
fn both_ways(scene: impl Fn(&Stage, bool)) {
    for switches in [true, false] {
        let stage = Stage::new();
        if !switches {
            stage.live.faults.next(LiveCall::Switch, LiveFault::Fails);
        }
        scene(&stage, switches);
    }
}

fn is_new(ended: Option<Result<Ended, impl std::fmt::Debug>>) -> bool {
    match ended.unwrap().unwrap() {
        Ended::NewRelease => true,
        Ended::OldRelease { .. } => false,
        other @ (Ended::NotOver { .. } | Ended::PutOff { .. }) => panic!("{other:?}"),
    }
}

#[test]
fn a_running_save_can_finish() {
    both_ways(|stage, switches| {
        let program = stage.program(Places::default());
        let visitor = stage.visitor("pupil-1", "a page");
        let running = run(program.pages.gate.save());
        let mut switch = Going::new(program.switcher.switch(&stage.order));
        assert!(switch.go_on().is_none(), "it does not wait for the save");
        // The other order would lock up: the router waits for the save, and the save for the switch.
        assert_eq!(run(stage.live.gate(&World::Live)), Ok(Gate::Open));
        assert!(matches!(stage.save(&visitor, "late"), Ok(Saved::Now(_))));
        assert!(switch.go_on().is_none());
        drop(running);
        assert_eq!(is_new(switch.go_on()), switches);
        assert!(stage.has("pupil-1", "late"), "the save is lost");
        drop(switch);
        assert_eq!(stage.check(&program), switches);
    });
}

/// Its time is over: closing the router's gate ends all the same, and the switch goes on.
#[test]
fn a_save_that_takes_too_long_holds_nobody_up() {
    both_ways(|stage, switches| {
        let program = stage.program(Places::default());
        let slow = run(program.pages.gate.save());
        let mut switch = Going::new(program.switcher.switch(&stage.order));
        assert!(switch.go_on().is_none(), "it does not wait for the save");
        program.pages.gate.saves_take_too_long();
        assert_eq!(is_new(switch.go_on()), switches);
        assert!(slow.was_ended());
        drop(switch);
        assert_eq!(stage.check(&program), switches);
    });
}

/// Its machine may still be working on the page. After a switch, or while saving is paused, the
/// database refuses what comes from there. After a way back, only the closed pass does: that is a
/// test of the router and of the access check.
#[test]
fn a_late_save_of_a_cut_page_never_counts() {
    let mut refused = 0;
    for place in 1.. {
        let stage = Stage::new();
        let visitor = stage.visitor("pupil-1", "a page");
        let program = stage.program(Places::ending_at(place));
        drop(Going::new(program.switcher.switch(&stage.order)).go_on());
        let old = Err(DataError::Refused(Refusal::OldRelease));
        if program.places.passed() < place {
            assert_eq!(stage.save(&visitor, "late"), old);
            break;
        }
        let calls = program.places.calls();
        // From the point on, a save that counts would be lost on the way back.
        if calls.iter().any(|call| call == "take a point") {
            let late = stage.save(&visitor, "late");
            assert!(
                late == Err(DataError::GateClosed) || late == old,
                "{late:?}"
            );
            refused += 1;
        }
        let program = stage.repair();
        stage.check(&program);
    }
    assert!(refused > 0);
}

/// A page view that was ended asks again, like one that comes now.
#[test]
fn whoever_waited_finds_one_release_with_saving_open() {
    both_ways(|stage, switches| {
        let program = stage.program(Places::default());
        let view = run(program.pages.gate.page());
        let running = run(program.pages.gate.save());
        let mut switch = Going::new(program.switcher.switch(&stage.order));
        assert!(switch.go_on().is_none());
        assert!(view.was_ended());
        let mut waits = Going::new(program.pages.gate.page());
        assert!(waits.go_on().is_none(), "a new page gets in");
        drop(running);
        assert_eq!(is_new(switch.go_on()), switches);
        drop(waits.go_on().expect("the page waits for ever"));
        drop(switch);
        // `check` looks at what was there each time that pages were let in.
        assert!(!program.pages.let_in.lock().unwrap().is_empty());
        assert_eq!(stage.check(&program), switches);
    });
}

/// The person sends it again, because nobody could say if it had worked.
#[test]
fn a_save_from_before_counts_once_after_a_way_back() {
    let stage = Stage::new();
    stage.live.faults.next(LiveCall::Switch, LiveFault::Fails);
    let visitor = stage.visitor("pupil-1", "a page");
    stage.save(&visitor, "twice").unwrap();
    let program = stage.program(Places::default());
    assert!(!is_new(Some(run(program.switcher.switch(&stage.order)))));
    assert!(matches!(
        stage.save(&visitor, "twice"),
        Ok(Saved::Before(_))
    ));
}
