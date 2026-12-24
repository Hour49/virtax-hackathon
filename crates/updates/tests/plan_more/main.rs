//! Tests of the builder, next to those in `tests/plan`, on the same stage.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[allow(dead_code)]
#[path = "../plan/stage.rs"]
mod stage;

use stage::{Row, Stage, old_work, test_work};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, Verdict, VersionResult};
use yours_updates::plan::{Event, GoesTo, PageFinding, Then, verdict_of};

const FAMILY: [Row<'_>; 2] = [("child", "top", &["ana"]), ("top", "main", &["ben"])];

/// Nobody knows about the parent, so its child waits. That holds up neither the update nor the
/// people: they go where the tests of the old versions let them.
#[test]
fn a_child_of_an_unsure_parent_does_not_hold_up_the_update() {
    let mut stage = Stage::new(&FAMILY);
    stage.is_built("top", 1);
    stage.all_pass_but("top", Some(Part::OwnerChecks));
    stage.finds("top", Part::OwnerChecks, Verdict::Unsure);
    assert_eq!(stage.result("child"), Some(VersionResult::ParentFailed));
    let again = test_work("top", 1, &[Part::OwnerChecks], &[]);
    assert_eq!(stage.work(), [again, old_work("top"), old_work("child")]);
    stage.old_is("top", Unsafe);
    stage.old_is("child", Safe);
    stage.happens(Event::Tested {
        without_the_owner: false,
    });
    assert_eq!(stage.goes_to("child"), GoesTo::OldVersion);
    assert_eq!(stage.decision("child").then, Then::WaitForParent);
    assert_eq!(stage.goes_to("top"), GoesTo::MainApp);
}

/// A test of the child ends while the owner says no to its parent, and then yes after all. The answer
/// is about the same two builds, so it is not lost.
#[test]
fn an_answer_about_a_child_counts_while_the_owner_thinks_again() {
    let mut stage = Stage::new(&FAMILY);
    stage.looks_different("top", 1);
    stage.owner_says("top", true);
    stage.is_built("child", 1);
    stage.owner_says("top", false);
    stage.all_pass_but("child", None);
    assert_eq!(stage.goes_to("child"), GoesTo::MainApp);
    stage.owner_says("top", true);
    assert_eq!(stage.goes_to("child"), GoesTo::NewVersion);
}

/// One page is redesigned and another one was cut off. The owner is not asked, so no yes can let the
/// unfinished comparison pass.
#[test]
fn a_redesigned_page_does_not_hide_one_that_was_not_compared() {
    let mut stage = Stage::new(&[("steps", "main", &["ana"])]);
    stage.is_built("steps", 1);
    stage.all_pass_but("steps", Some(Part::Comparison));
    let pages = [PageFinding::Redesigned, PageFinding::NotCompared];
    stage.finds("steps", Part::Comparison, verdict_of(pages));
    assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
    assert_eq!(stage.decision("steps").then, Then::TestAgain);
}
