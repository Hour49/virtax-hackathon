//! What the owner decides, and what they don't.

use crate::stage::{Stage, V, ask_work, build_work, new, old_work, owner};
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::{OwnerAnswer, Part, Sharing, UpdateState, Verdict, VersionResult};
use yours_testkit::build::{operation, version, wish};
use yours_updates::plan::{Event, GoesTo, Refused, Then, sharing_of_new_build};

const ONE: [crate::stage::Row<'_>; 1] = [("steps", "main", &["ana"])];

fn tested(without_the_owner: bool) -> Event {
    Event::Tested { without_the_owner }
}

/// A page looks different, and the check passes. The update asks before it goes on.
#[test]
fn the_owner_is_asked_before_the_switch() {
    let mut stage = Stage::new(&ONE);
    stage.looks_different("steps", 1);
    assert_eq!(stage.result("steps"), Some(VersionResult::NeedsPerson));
    assert_eq!(stage.decision("steps").then, Then::AskOwner);
    assert_eq!(stage.work(), [ask_work("steps", 1), old_work("steps")]);
    stage.old_is("steps", Safe);
    let asked = Refused::OwnerIsAsked(vec![version("steps")]);
    stage.refuses(&tested(false), &asked);

    let mut yes = stage.clone();
    yes.owner_says("steps", true);
    assert_eq!(yes.result("steps"), Some(VersionResult::Passed));
    assert_eq!(yes.work(), []);
    yes.happens(tested(false));

    let mut no = stage.clone();
    no.owner_says("steps", false);
    assert_eq!(no.result("steps"), Some(VersionResult::Failed));
    assert_eq!(no.goes_to("steps"), GoesTo::OldVersion);
    assert_eq!(no.work(), [build_work("steps", None, 2)]);
    no.happens(tested(false));
}

/// No answer: the old version if it is safe, otherwise the main app. The answer still counts later,
/// also after the switch, but not in the middle of it.
#[test]
fn without_an_answer_nobody_sees_the_new_page() {
    let mut stage = Stage::new(&ONE);
    stage.looks_different("steps", 1);
    let mut safe = stage.clone();
    safe.old_is("steps", Safe);
    safe.happens(tested(true));
    assert_eq!(safe.sends("ana", &wish("steps")), wish("steps"));

    stage.old_is("steps", yours_core::version::OldVersionSafety::Unsafe);
    stage.goes_on_to(UpdateState::Switching);
    assert_eq!(stage.goes_to("steps"), GoesTo::MainApp);
    let says = owner(&new("steps", 1), true);
    let switching = Refused::WrongState(UpdateState::Switching);
    stage.refuses_of("steps", says, &switching);
    stage.happens(Event::Switched(operation("the-switch")));
    assert_eq!(stage.work(), [ask_work("steps", 1)]);
    stage.owner_says("steps", true);
    assert_eq!(stage.sends("ana", &wish("steps")), wish("steps-1"));
}

/// A yes to a page is a yes to this page only: it doesn't help a failed test, a missing one, or the
/// next build.
#[test]
fn a_yes_counts_for_one_question() {
    let mut stage = Stage::new(&ONE);
    stage.is_built("steps", 1);
    let says = |number| owner(&new("steps", number), true);
    stage.refuses_of("steps", says(1), &Refused::NotAsked);
    stage.finds("steps", Part::Comparison, Verdict::LooksDifferent);
    // Other tests are missing, so nobody has asked yet.
    stage.refuses_of("steps", says(1), &Refused::NotAsked);
    stage.all_pass_but("steps", Some(Part::Comparison));
    stage.owner_says("steps", true);
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    assert_eq!(stage.result("steps"), Some(VersionResult::Failed));

    stage.looks_different("steps", 2);
    assert_eq!(stage.result("steps"), Some(VersionResult::NeedsPerson));
    stage.refuses_of("steps", says(1), &Refused::OtherBuild);

    let mut passed = Stage::new(&ONE);
    passed.passes("steps", 1);
    passed.refuses_of("steps", says(1), &Refused::NotAsked);
}

/// The owner can look again before the switch. The last answer counts.
#[test]
fn the_owner_can_change_their_mind() {
    let mut stage = Stage::new(&ONE);
    stage.looks_different("steps", 1);
    for (is_fine, result) in [
        (true, VersionResult::Passed),
        (false, VersionResult::Failed),
        (true, VersionResult::Passed),
    ] {
        stage.owner_says("steps", is_fine);
        assert_eq!(stage.result("steps"), Some(result));
    }
    // A no began a new try, so the old question is over.
    stage.owner_says("steps", false);
    stage.begins("steps", 2);
    let says = V::OwnerSays {
        build: new("steps", 1),
        answer: OwnerAnswer {
            by: yours_testkit::build::person("owner-1"),
            is_fine: true,
            also_unseen: false,
        },
    };
    stage.refuses_of("steps", says, &Refused::OtherBuild);
}

/// The factory and the approval count for one build. Its people keep their wish, in private forks.
#[test]
fn shared_code_that_was_built_again_needs_a_new_approval() {
    use Sharing::{
        Candidate, FactoryFailed, InFactory, OwnerRefused, Private, Shared, WaitingForOwner,
    };
    for (before, after) in [
        (Private, Private),
        (Candidate, Candidate),
        (InFactory, Candidate),
        (FactoryFailed, Candidate),
        (WaitingForOwner, Candidate),
        (OwnerRefused, OwnerRefused),
        (Shared, Candidate),
    ] {
        assert_eq!(sharing_of_new_build(before, false), after, "{before:?}");
        assert_eq!(sharing_of_new_build(before, true), before);
    }
}
