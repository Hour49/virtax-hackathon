//! Its own check passed, and it passes without the wish too. So it proves nothing, and a person decides (spec 05,
//! "Does the check still prove something?"). The row says so as `OwnCheck: LooksDifferent`.

use crate::stage::{Stage, ask_work, build_work, old_work};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, UpdateState, Verdict, VersionResult};
use yours_testkit::build::version;
use yours_updates::plan::{Event, GoesTo, Refused, Then};

const ONE: [crate::stage::Row<'_>; 1] = [("steps", "main", &["ana"])];

fn proves_nothing(number: u8) -> Stage {
    let mut stage = Stage::new(&ONE);
    for failed in 1..number {
        stage.fails("steps", failed);
    }
    stage.is_built("steps", number);
    stage.finds("steps", Part::OwnCheck, Verdict::LooksDifferent);
    stage.all_pass_but("steps", Some(Part::OwnCheck));
    stage
}

#[test]
fn the_owner_is_asked_and_nobody_is_moved_before() {
    let mut stage = proves_nothing(1);
    assert_eq!(stage.result("steps"), Some(VersionResult::NeedsPerson));
    assert_eq!(stage.decision("steps").then, Then::AskOwner);
    assert_eq!(stage.goes_to("steps"), GoesTo::MainApp);
    assert_eq!(stage.work(), [ask_work("steps", 1), old_work("steps")]);
    stage.old_is("steps", Safe);
    let asked = Refused::OwnerIsAsked(vec![version("steps")]);
    let without_the_owner = false;
    stage.refuses(&Event::Tested { without_the_owner }, &asked);
    stage.owner_says("steps", true);
    assert_eq!(stage.goes_to("steps"), GoesTo::NewVersion);
}

/// A second answer can't make it a proof.
#[test]
fn a_pass_after_it_changes_nothing() {
    let mut stage = proves_nothing(1);
    stage.finds("steps", Part::OwnCheck, Verdict::Passed);
    assert_eq!(stage.result("steps"), Some(VersionResult::NeedsPerson));
}

/// For each try, not only for the last one.
#[test]
fn after_a_no_no_try_is_left() {
    for number in 1..=3 {
        for (old, to, then) in [
            (Safe, GoesTo::OldVersion, Then::TellOwner),
            (Unsafe, GoesTo::MainApp, Then::TellOwnerAndUser),
        ] {
            let mut stage = proves_nothing(number);
            stage.owner_says("steps", false);
            assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
            assert_eq!(stage.work(), [old_work("steps")]);
            let next = crate::stage::V::TryBegins {
                parent: None,
                number: number + 1,
            };
            stage.refuses_of("steps", next, &Refused::NoTryLeft);
            stage.old_is("steps", old);
            let decision = stage.decision("steps");
            assert_eq!((decision.goes_to, decision.then), (to, then));
            stage.goes_on_to(UpdateState::Done);
            let is_impossible = !stage.impossible().is_empty();
            assert_eq!(is_impossible, old == Unsafe);
        }
    }
}

/// The owner can look again, as with every question.
#[test]
fn a_yes_after_the_no_still_counts() {
    let mut stage = proves_nothing(1);
    stage.owner_says("steps", false);
    stage.owner_says("steps", true);
    assert_eq!(stage.goes_to("steps"), GoesTo::NewVersion);
}

/// Then it is the code that is wrong, and another try can repair that.
#[test]
fn when_another_test_fails_the_next_try_comes() {
    let mut stage = proves_nothing(1);
    stage.finds("steps", Part::OwnerChecks, Verdict::Failed);
    assert!(stage.work().contains(&build_work("steps", None, 2)));
    assert_eq!(stage.decision("steps").then, Then::TryAgain);
}
