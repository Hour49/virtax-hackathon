//! What is cleared up after a switch, and what has to stay.

use crate::stage::{BROKEN, GOOD, NEW, Now, Program, Stage, Wish, a_wish};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::live::AccessChange;
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Sharing, UpdateState, WishState};
use yours_testkit::build::{main_app, person, school_time, version};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::run;

fn has_a_build(stage: &Stage, id: &str) -> bool {
    stage.version(id).build.is_some()
}

/// Its people went to the new one. The row stays, because the wish and its story are kept.
#[test]
fn an_old_version_goes_when_everybody_has_the_new_one() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let old = stage.version("steps");
    let program = stage.updates();
    assert!(stage.check(&program));
    let row = stage.version("steps");
    assert_eq!((row.build, row.words), (None, old.words));
    assert!(!row.cannot_start);
}

/// Neither the old version nor the wish of somebody who could not come along is thrown away.
#[test]
fn what_did_not_come_along_is_kept_and_marked() {
    let stage = Stage::new(&[
        a_wish("unsafe", &["pupil-1"], &[BROKEN; 3], Some(Unsafe)),
        a_wish("safe", &["pupil-2"], &[BROKEN; 3], Some(Safe)),
    ]);
    let program = stage.updates();
    assert!(stage.check(&program));
    for (id, cannot_start) in [("unsafe", true), ("safe", false)] {
        assert!(has_a_build(&stage, id));
        assert_eq!(stage.version(id).cannot_start, cannot_start, "{id}");
        // The new builds that failed have nothing left.
        let new = stage.candidate(id).unwrap().version;
        assert!(!has_a_build(&stage, new.as_str()));
    }
}

/// The author went back to the main app and may return to the wish. So it is carried over as well, and
/// its new version stays, although nobody uses it now.
#[test]
fn a_version_whose_author_may_return_counts_as_used() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    stage.moves("pupil-1", "main");
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "main");
    let new = stage.candidate("steps").unwrap().version;
    assert!(has_a_build(&stage, new.as_str()));
    assert!(!has_a_build(&stage, "steps"));
    stage.moves("pupil-1", new.as_str());
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert!(stage.has("pupil-1", "steps", "kept"));
}

/// The author has another version now, and nobody else uses this one.
#[test]
fn a_version_that_nobody_can_come_back_to_goes() {
    let stage = Stage::new(&[
        a_wish("first", &["pupil-1"], &[GOOD], None),
        a_wish("second", &["pupil-1"], &[GOOD], None),
    ]);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "second, new");
    assert!(!has_a_build(&stage, "first"));
    let orders = stage.builds.orders();
    assert_eq!(orders.len(), 1, "only the one that is used is carried over");
}

/// A version that others may join is carried over, also when nobody uses it now. It is somebody else's
/// parent just the same.
#[test]
fn a_shared_version_and_the_parent_of_a_used_one_count_as_used() {
    let child = Wish {
        parent: "parent",
        ..a_wish("child", &["pupil-2"], &[BROKEN; 3], Some(Safe))
    };
    let stage = Stage::new(&[
        a_wish("shared", &["pupil-1"], &[BROKEN; 3], Some(Safe)),
        a_wish("parent", &["pupil-3"], &[GOOD], None),
        child,
    ]);
    stage.change_version("shared", |record| record.sharing = Sharing::Shared);
    for (name, id) in [("pupil-1", "parent"), ("pupil-3", "child")] {
        stage.moves(name, id);
    }
    stage.moves("pupil-1", "child");
    let program = stage.updates();
    assert!(stage.check(&program));
    assert!(has_a_build(&stage, "shared"), "others may still join it");
    assert_eq!(stage.uses("pupil-2"), "child, old");
    // The next update needs it, to see what the wish changed.
    assert!(has_a_build(&stage, "parent"));
}

/// Somebody tries a wish of the old release while the end is cleared up. Their trial goes on.
#[test]
fn a_version_that_somebody_tries_is_kept() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Done {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    let trial = AccessChange::StartTrial {
        version: version("steps"),
        until: school_time().plus(600),
    };
    stage.change("pupil-2", trial);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(has_a_build(&stage, "steps"));
}

/// Wishes that are only being built or tried belong to the wish builder.
#[test]
fn a_wish_that_is_not_accepted_yet_is_left_alone() {
    let stage = Stage::new(&[
        a_wish("draft", &[], &[GOOD], None),
        a_wish("steps", &["pupil-1"], &[GOOD], None),
    ]);
    stage.change_version("draft", |record| {
        record.state = WishState::Trying;
        // On the main app, as an author who may return is.
        record.author = person("pupil-5");
    });
    let before = stage.version("draft");
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.version("draft"), before);
    assert_eq!(stage.builds.orders().len(), 1);
}

fn done_but_not_cleared(stage: &Stage) -> Program {
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Done {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    program
}

/// Whatever fails while it is cleared up, the next call does it again, and people use the new release
/// meanwhile.
#[test]
fn clearing_up_goes_on_after_a_failure() {
    let stage = Stage::new(&crate::walk::SCHOOL);
    let program = done_but_not_cleared(&stage);
    for _ in 0..3 {
        stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
        let now = run(program.updates.go_on());
        assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
        assert!(!stage.record().cleared_up);
        assert_eq!(stage.uses("pupil-1"), "carried, new");
        let main = main_app(NEW);
        assert!(run(stage.fleet.lease(&World::Live, &main)).is_ok());
    }
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}
