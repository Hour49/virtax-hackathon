//! What is cleared up after a switch, and what has to stay.

use crate::stage::{BROKEN, GOOD, LOSES, NEW, Now, Program, Stage, Wish, a_wish};
use yours_core::ids::VersionId;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::AccessChange;
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Sharing, UpdateState, VersionRecord, WishState};
use yours_testkit::build::{main_app, person, release, school_time, version};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::places::Places;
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
    assert_eq!(stage.times_asked("records of pupil-1 in steps"), 1);
    // They are there because they want to be, so our page has nothing to tell them.
    assert_eq!(stage.record().used_before, [].into());
    let new = stage.candidate("steps").unwrap().version;
    assert!(has_a_build(&stage, new.as_str()));
    assert!(!has_a_build(&stage, "steps"));
    stage.moves("pupil-1", new.as_str());
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert!(stage.has("pupil-1", "steps", "kept"));
}

/// The same if the new version was found bad: only with a new one that passed may the old one go.
#[test]
fn a_version_that_nobody_uses_now_is_kept_like_any_other() {
    for (old, cannot_start) in [(Safe, false), (Unsafe, true)] {
        let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[LOSES; 3], Some(old))]);
        stage.moves("pupil-1", "main");
        let program = stage.updates();
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "main");
        let row = stage.version("steps");
        assert_eq!(
            (row.build.is_some(), row.cannot_start),
            (true, cannot_start)
        );
        assert_eq!(stage.times_asked("records of pupil-1 in steps"), 3);
    }
}

/// The author said yes to both, and uses only one of them now. Both are theirs.
#[test]
fn a_person_can_return_to_each_of_their_wishes() {
    let stage = Stage::new(&[
        a_wish("first", &["pupil-1"], &[GOOD], None),
        a_wish("second", &["pupil-1"], &[GOOD], None),
    ]);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "second, new");
    for id in ["first", "second"] {
        assert!(!has_a_build(&stage, id));
        let new = stage.candidate(id).unwrap().version;
        assert!(has_a_build(&stage, new.as_str()));
        stage.moves("pupil-1", new.as_str());
        assert_eq!(stage.uses("pupil-1"), format!("{id}, new"));
        assert!(stage.has("pupil-1", id, "kept"));
    }
}

/// An earlier update has made the second one from the first, and could not clear up. Nobody goes back
/// from a version to the one that it replaced.
#[test]
fn a_version_that_was_replaced_by_a_newer_one_goes() {
    let stage = Stage::new(&[
        a_wish("first", &["pupil-1"], &[GOOD], None),
        a_wish("second", &["pupil-1"], &[GOOD], None),
    ]);
    stage.change_version("first", |record| {
        record.build.as_mut().unwrap().release = release("release-0");
    });
    let family = stage.version("first").family;
    stage.change_version("second", |record| record.family = family);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert!(!has_a_build(&stage, "first"));
    let orders = stage.builds.orders();
    assert_eq!(orders.len(), 1, "only the newer one is carried over");
    assert_eq!(orders[0].old.id, version("second"));
}

/// The author is not in the school any more, and somebody else uses the version.
#[test]
fn a_version_does_not_need_its_author() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-2"], &[GOOD], None)]);
    stage.change_version("steps", |record| record.author = person("somebody-gone"));
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-2"), "steps, new");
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
        copies: None,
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

/// The clearing up has read the rows, and before it writes one of them, somebody else changes that row, each
/// time in another way.
fn meanwhile(stage: &Stage, id: VersionId, changes: Vec<fn(&mut VersionRecord)>) -> Program {
    let ledger = stage.ledger.clone();
    let times = changes.len();
    let mut changes = changes.into_iter();
    let program = stage.start(Places::meanwhile("replace_version", times, move || {
        let mut row = run(ledger.version(&id)).unwrap().unwrap();
        changes.next().unwrap()(&mut row);
        run(ledger.save_version(&row)).unwrap();
    }));
    assert_eq!(run(program.updates.recover()), Ok(()));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    program
}

/// Its author uses a wish that is built on it, so they have said yes to it. The ledger hears of that only
/// now, right after another change.
#[test]
fn a_yes_that_is_written_down_during_the_clearing_up_stays() {
    let child = Wish {
        parent: "unsafe",
        ..a_wish("child", &["pupil-1"], &[GOOD], Some(Unsafe))
    };
    let stage = Stage::new(&[a_wish("unsafe", &[], &[BROKEN; 3], Some(Unsafe)), child]);
    stage.change_version("unsafe", |row| {
        row.state = WishState::Trying;
        row.sharing = Sharing::WaitingForOwner;
    });
    drop(done_but_not_cleared(&stage));
    assert_eq!(stage.version("unsafe").state, WishState::Trying);
    let changes: Vec<fn(&mut VersionRecord)> =
        vec![|row| row.sharing = Sharing::OwnerRefused, |row| {
            row.state = WishState::Accepted
        }];
    let program = meanwhile(&stage, version("unsafe"), changes);
    assert!(stage.check(&program));
    let row = stage.version("unsafe");
    assert_eq!(
        (row.state, row.sharing, row.cannot_start),
        (WishState::Accepted, Sharing::OwnerRefused, true)
    );
}

/// The new build of a shared version is offered to the factory again. Somebody has said something about it
/// already, and that counts more. The first change is about something else, so the offer is still open then.
#[test]
fn an_answer_about_sharing_during_the_clearing_up_stays() {
    let shared = || {
        let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
        stage.change_version("steps", |row| row.sharing = Sharing::Shared);
        drop(done_but_not_cleared(&stage));
        let new = stage.candidate("steps").unwrap().version;
        assert_eq!(stage.version(new.as_str()).sharing, Sharing::Private);
        (stage, new)
    };
    let another: fn(&mut VersionRecord) = |row| row.state = WishState::Live;
    let refused: fn(&mut VersionRecord) = |row| row.sharing = Sharing::OwnerRefused;
    for (changes, sharing) in [
        (vec![another], Sharing::Candidate),
        (vec![another, refused], Sharing::OwnerRefused),
    ] {
        let (stage, new) = shared();
        let program = meanwhile(&stage, new.clone(), changes);
        assert!(stage.check(&program));
        let row = stage.version(new.as_str());
        assert_eq!((row.state, row.sharing), (WishState::Live, sharing));
    }
}
