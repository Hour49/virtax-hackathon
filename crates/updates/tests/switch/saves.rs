//! No save is lost, and none counts twice.
//!
//! What a held save becomes is the router's job (`apps/control/tests/router/gate.rs`). What it needs
//! from the switch is here: whoever is let in finds one release, with saving open.

use crate::outside::Places;
use crate::stage::{Going, Stage};
use yours_core::access::Refusal;
use yours_core::ports::live::{DataError, Gate, ReleaseState, Saved};
use yours_core::serves::World;
use yours_testkit::live::{LiveCall, LiveFault};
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
        other @ Ended::NotOver { .. } => panic!("{other:?}"),
    }
}

#[test]
fn a_running_page_finishes_its_saves() {
    both_ways(|stage, switches| {
        let program = stage.program(Places::default());
        let visitor = stage.visitor("pupil-1", "a page");
        let page = run(program.pages.gate.page());
        let mut switch = Going::new(program.switcher.switch(&stage.order));
        assert!(switch.go_on().is_none(), "it does not wait for the page");
        // The other order would lock up: the page waits for its save, and the switch for the page.
        assert_eq!(run(stage.live.gate(&World::Live)), Ok(Gate::Open));
        assert!(matches!(stage.save(&visitor, "late"), Ok(Saved::Now(_))));
        assert!(switch.go_on().is_none());
        drop(page);
        assert_eq!(is_new(switch.go_on()), switches);
        assert!(stage.has("pupil-1", "late"), "the save is lost");
        assert_eq!(stage.check(&program), switches);
    });
}

/// The router has cut a page, and its machine goes on by itself.
#[test]
fn a_late_save_of_a_cut_page_never_counts_during_the_switch() {
    let mut refused = 0;
    for place in 1.. {
        let stage = Stage::new();
        let visitor = stage.visitor("pupil-1", "a page");
        let program = stage.program(Places::ending_at(place));
        drop(Going::new(program.switcher.switch(&stage.order)).go_on());
        if program.places.passed() < place {
            assert_eq!(
                stage.save(&visitor, "late"),
                Err(DataError::Refused(Refusal::OldRelease))
            );
            break;
        }
        let calls = program.places.calls.lock().unwrap().clone();
        // From the point on, a save that counts would be lost on the way back.
        if calls.iter().any(|call| call == "take a point") {
            let late = stage.save(&visitor, "late");
            let old = Err(DataError::Refused(Refusal::OldRelease));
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

#[test]
fn whoever_waited_finds_one_release_with_saving_open() {
    both_ways(|stage, switches| {
        let program = stage.program(Places::default());
        let page = run(program.pages.gate.page());
        let mut switch = Going::new(program.switcher.switch(&stage.order));
        assert!(switch.go_on().is_none());
        let mut waits = Going::new(program.pages.gate.page());
        assert!(waits.go_on().is_none(), "a new page gets in");
        drop(page);
        assert_eq!(is_new(switch.go_on()), switches);
        drop(waits.go_on().expect("the page waits for ever"));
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
