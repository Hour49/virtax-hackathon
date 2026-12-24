//! Which versions are marked with `cannot_start`. The router sends their people to the main app.

use crate::stage::{Row, Stage};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::UpdateState::{Done, Switching};
use yours_core::version::{Part, Verdict};
use yours_testkit::build::operation;
use yours_updates::plan::Event;

const FAMILY: [Row<'_>; 3] = [
    ("child", "middle", &["ana"]),
    ("middle", "top", &["ben"]),
    ("top", "main", &["cleo"]),
];

/// No try is left for the top one, and no old version is safe.
fn given_up() -> Stage {
    let mut stage = Stage::new(&FAMILY);
    for number in 1..=3 {
        stage.fails("top", number);
    }
    for id in ["top", "middle", "child"] {
        stage.old_is(id, Unsafe);
    }
    stage
}

/// Before the switch the old release is live, and all old versions work on it.
#[test]
fn nobody_is_marked_before_the_switch() {
    let mut stage = given_up();
    assert!(stage.impossible().is_empty());
    let mut stopped = stage.clone();
    stopped.happens(Event::Stopped);
    assert!(stopped.impossible().is_empty());
    stage.goes_on_to(Switching);
    assert!(stage.impossible().is_empty());
    let mut never = stage.clone();
    never.happens(Event::SwitchNeverHappened(operation("the-switch")));
    assert!(never.impossible().is_empty());
    stage.happens(Event::Switched(operation("the-switch")));
    assert_eq!(stage.impossible(), ["child", "middle", "top"]);
}

/// The third try decides, not the first two.
#[test]
fn a_version_is_not_marked_while_a_try_is_left() {
    let mut stage = Stage::new(&FAMILY);
    stage.fails("top", 1);
    for id in ["top", "middle", "child"] {
        stage.old_is(id, Unsafe);
    }
    stage.goes_on_to(Done);
    assert!(stage.impossible().is_empty());
    stage.fails("top", 2);
    stage.begins("top", 3);
    assert!(stage.impossible().is_empty());
    let mut passed = stage.clone();
    passed.of("top", crate::stage::built("top", 3));
    passed.all_pass_but("top", None);
    assert!(passed.impossible().is_empty());
    stage.fails("top", 3);
    assert_eq!(stage.impossible(), ["child", "middle", "top"]);
}

/// Each old version counts for itself, also when the one below or above it is not safe. One that
/// nobody tested is not marked: people don't go to it, but the test can still show that it works.
#[test]
fn a_safe_or_untested_old_version_is_not_marked() {
    let mut stage = Stage::new(&FAMILY);
    for number in 1..=3 {
        stage.fails("top", number);
    }
    stage.old_is("top", Safe);
    stage.old_is("middle", Unsafe);
    stage.old_is("child", Safe);
    stage.goes_on_to(Done);
    assert_eq!(stage.impossible(), ["middle"]);

    let mut late = Stage::new(&[("steps", "main", &["ana"])]);
    late.passes("steps", 1);
    late.goes_on_to(Done);
    late.finds("steps", Part::OwnCheck, Verdict::Failed);
    for number in 2..=3 {
        late.fails("steps", number);
    }
    assert!(late.impossible().is_empty());
    late.old_is("steps", Unsafe);
    assert_eq!(late.impossible(), ["steps"]);
}
