//! Which versions come along, on what they are built, and which ones go in the end.

use crate::stage::{BROKEN, GOOD, How, LOOKS_NEW, Now, Program, Stage, Wish, a_wish, answer};
use std::collections::BTreeSet;
use yours_core::ports::fleet::{Fleet, Retire};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Sharing, UpdateState, WishState};
use yours_testkit::build::{release, version};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::run;

fn has_a_build(stage: &Stage, id: &str) -> bool {
    stage.version(id).build.is_some()
}

fn is_from_an_earlier_release(stage: &Stage, id: &str) {
    stage.change_version(id, |record| {
        record.build.as_mut().unwrap().release = release("release-0");
    });
}

fn until(stage: &Stage, program: &Program, state: UpdateState) {
    while stage.record().state != state {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
}

/// The last update has replaced the parent, and the child could not come along: it still stands on the
/// old one. This time it makes it.
#[test]
fn a_replaced_parent_comes_along_when_a_child_still_needs_it() {
    let child = Wish {
        parent: "first",
        ..a_wish("child", &["pupil-2"], &[GOOD], None)
    };
    let first = a_wish("first", &["pupil-1"], &[GOOD], None);
    let second = a_wish("second", &["pupil-1"], &[GOOD], None);
    let stage = Stage::new(&[first, child, second]);
    is_from_an_earlier_release(&stage, "first");
    let family = stage.version("first").family;
    stage.change_version("second", |record| record.family = family);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-2"), "child, new");
    let orders = stage.builds.orders().into_iter();
    let orders: BTreeSet<_> = orders.map(|order| order.old.id).collect();
    assert_eq!(orders, ["child", "first", "second"].map(version).into());
}

/// Nobody has said yes to the newer one, so it takes nothing away from the old one.
#[test]
fn a_version_is_not_replaced_by_one_that_is_only_tried() {
    let stage = Stage::new(&[
        a_wish("first", &["pupil-1"], &[GOOD], None),
        a_wish("second", &[], &[GOOD], None),
    ]);
    stage.moves("pupil-1", "main");
    is_from_an_earlier_release(&stage, "first");
    let family = stage.version("first").family;
    stage.change_version("second", |record| {
        record.family = family;
        record.state = WishState::Trying;
    });
    let program = stage.updates();
    assert!(stage.check(&program));
    let orders = stage.builds.orders();
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0].old.id, version("first"));
    assert!(stage.candidate("first").is_some());
}

/// Ana has said yes: the live database knows it, and the ledger failed before it was written down there. The
/// new version is hers all the same, and nobody would settle it later.
#[test]
fn a_yes_that_the_ledger_does_not_know_yet_counts_for_the_new_version() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    stage.change_version("steps", |record| record.state = WishState::Trying);
    let program = stage.program();
    stage.begins(&program);
    until(&stage, &program, UpdateState::VersionsTested);
    let new = stage.candidate("steps").unwrap().version;
    assert_eq!(stage.version(new.as_str()).state, WishState::Accepted);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// The owner changes a "yes" to a "no", and what was built on that version begins again. Its earlier
/// failures were on something that is gone, so the AI does not hear of them.
#[test]
fn a_child_begins_again_on_another_build_of_its_parent() {
    let top = a_wish("top", &["pupil-1"], &[LOOKS_NEW, GOOD], Some(Safe));
    let child = Wish {
        parent: "top",
        ..a_wish("child", &["pupil-2"], &[BROKEN, LOOKS_NEW], Some(Safe))
    };
    let stage = Stage::new(&[top, child]);
    let program = stage.program();
    stage.begins(&program);
    let about_top = program.questions().remove(0);
    let updates = &program.updates;
    assert_eq!(run(updates.owner_says(&answer(&about_top, true))), Ok(()));
    let about_child = program.questions().remove(0);
    assert_eq!(about_child.version, version("child"));
    assert_eq!(run(updates.owner_says(&answer(&about_top, false))), Ok(()));
    let about_child = program.questions().remove(0);
    assert_eq!(run(updates.owner_says(&answer(&about_child, true))), Ok(()));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-2"), "child, new");

    let orders = stage.builds.orders();
    let ids: BTreeSet<_> = orders.iter().map(|order| &order.version).collect();
    assert_eq!(ids.len(), 6, "each try makes a version of its own");
    assert_eq!(orders.len(), 6);
    for order in &orders {
        assert_eq!(order.last_failure.is_some(), order.number > 1, "{order:?}");
    }
}

/// The old one could not start with the last release. The new one passed its tests with this one.
#[test]
fn a_version_that_could_not_start_can_come_back() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    stage.moves("pupil-1", "main");
    stage.change_version("steps", |record| record.cannot_start = true);
    let program = stage.updates();
    assert!(stage.check(&program));
    let new = stage.candidate("steps").unwrap().version;
    assert!(!stage.version(new.as_str()).cannot_start);
}

/// The user said no to the child, so it keeps nothing from going.
#[test]
fn a_refused_wish_does_not_keep_what_it_was_built_on() {
    let child = Wish {
        parent: "top",
        ..a_wish("child", &[], &[], None)
    };
    let stage = Stage::new(&[a_wish("top", &["pupil-1"], &[GOOD], None), child]);
    stage.change_version("child", |record| record.state = WishState::Refused);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert!(!has_a_build(&stage, "top"));
}

/// People are back in while the end is cleared up.
#[test]
fn a_version_that_somebody_uses_again_is_kept() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    until(&stage, &program, UpdateState::Done);
    stage.moves("pupil-1", "steps");
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(has_a_build(&stage, "steps"));
}

/// Two accepted versions of one wish. The newer one came along, so nobody goes back to the other one.
#[test]
fn a_version_that_failed_goes_when_a_newer_one_of_its_wish_came_along() {
    let stage = Stage::new(&[
        a_wish("first", &["pupil-1"], &[BROKEN; 3], Some(Safe)),
        a_wish("second", &["pupil-1"], &[GOOD], None),
    ]);
    let family = stage.version("first").family;
    stage.change_version("second", |record| record.family = family);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "first, new");
    assert!(!has_a_build(&stage, "first"));
}

/// The clearing up offers the new build to the owner and is cut off. The owner approves it before the
/// clearing up goes on.
#[test]
fn an_approval_during_the_clearing_up_stays() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    stage.change_version("steps", |record| record.sharing = Sharing::Shared);
    let program = stage.program();
    stage.begins(&program);
    until(&stage, &program, UpdateState::Done);
    let faults = &stage.ledger.faults;
    faults.next(LedgerCall::Save, LedgerFault::FailsButDone);
    program.why_not_now();
    let new = stage.candidate("steps").unwrap().version;
    let sharing = || stage.version(new.as_str()).sharing;
    assert_eq!(sharing(), Sharing::Candidate);
    stage.change_version(new.as_str(), |record| record.sharing = Sharing::Shared);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(sharing(), Sharing::Shared);
}

/// Nobody was moved, so all old versions work as before, also those that could not have come along.
#[test]
fn an_update_that_was_stopped_marks_no_version() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[BROKEN; 3], Some(Unsafe))]);
    let program = stage.program();
    stage.begins(&program);
    until(&stage, &program, UpdateState::Ready);
    assert_eq!(run(program.updates.stop("another day")), Ok(()));
    assert!(matches!(program.ends(), How::Stopped { .. }));
    assert!(!stage.check(&program));
    assert!(!stage.version("steps").cannot_start);
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// A version is used and what it is built on is gone, which should never happen. No update can sort its
/// versions then, but the owner can still end the one that waits.
#[test]
fn an_update_that_cannot_sort_the_versions_can_be_stopped() {
    let child = Wish {
        parent: "top",
        ..a_wish("child", &["pupil-2"], &[GOOD], None)
    };
    let stage = Stage::new(&[a_wish("top", &["pupil-1"], &[GOOD], None), child]);
    stage.moves("pupil-1", "main");
    let program = stage.program();
    stage.begins(&program);
    until(&stage, &program, UpdateState::Ready);
    let top = Retire::Version(version("top"));
    run(stage.fleet.retire(&top)).unwrap();
    assert!(program.why_not_now().contains("has no build"));
    assert_eq!(run(program.updates.stop("something is wrong")), Ok(()));
    assert!(matches!(program.ends(), How::Stopped { .. }));
    assert_eq!(stage.uses("pupil-2"), "child, old");
}
