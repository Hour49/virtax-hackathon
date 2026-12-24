//! One update from start to end, without trouble.

use crate::stage::{BROKEN, GOOD, How, NOT_USABLE, Stage, Wish, a_wish, id};
use yours_core::ports::live::Gate;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{How as Came, Sharing, UpdateState};
use yours_testkit::build::{release, wish};
use yours_testkit::run;

/// One comes along, one is built again, and two do not make it: the old version of the one is safe with
/// the new data, and that of the other is not.
pub const SCHOOL: [Wish; 4] = [
    a_wish("carried", &["pupil-1"], &[GOOD], None),
    a_wish("rebuilt", &["pupil-2"], &[BROKEN, GOOD], Some(Unsafe)),
    a_wish("lost", &["pupil-3"], &[BROKEN; 3], Some(Unsafe)),
    a_wish("kept", &["pupil-4"], &[BROKEN; 3], Some(Safe)),
];

#[test]
fn everybody_goes_where_the_tests_say_and_nothing_is_lost() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    let update = stage.begins(&program);
    assert_eq!(stage.record().id, update);
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));

    let now = ["pupil-1", "pupil-2", "pupil-3", "pupil-4", "pupil-5"].map(|name| stage.uses(name));
    let expected = ["carried, new", "rebuilt, new", "main", "kept, old", "main"];
    assert_eq!(now, expected);
    for wish in SCHOOL {
        let who = wish.people[0];
        assert!(stage.has(who, wish.id, "kept"), "{} lost a record", wish.id);
    }
    for (who, wish) in [("pupil-1", "carried"), ("pupil-2", "rebuilt")] {
        assert!(stage.saves(who, wish, "after"), "{who} cannot save");
    }
}

/// The owner's page tells it, also long after the update. The change of the third one does not fit any more, so
/// already its first try asks the AI.
#[test]
fn the_ledger_keeps_how_each_version_came_along() {
    let stage = Stage::new(&[
        SCHOOL[0],
        SCHOOL[1],
        a_wish("asked", &["pupil-3"], &["written again"], None),
        a_wish(
            "late",
            &["pupil-4"],
            &[NOT_USABLE, BROKEN, "written again"],
            None,
        ),
    ]);
    assert!(stage.check(&stage.updates()));
    let update = stage.record();
    assert!(update.cleared_up);
    for (wish, how, number) in [
        ("carried", Came::CarriedOver, 1),
        ("rebuilt", Came::Rebuilt, 2),
        ("asked", Came::Rebuilt, 1),
        ("late", Came::Rebuilt, 3),
    ] {
        assert_eq!(stage.candidate(wish).unwrap().how, Some(how), "{wish}");
        let tries = update.versions[&id(wish)].tries.as_ref().unwrap();
        assert_eq!(tries.number, number, "{wish}");
    }
}

/// Until the switch, everybody uses what they used, and only the switch holds their pages.
#[test]
fn nobody_notices_the_tests() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    let mut pieces = 0;
    while stage.record().state != UpdateState::Ready {
        assert!(pieces < 100, "it never comes to the switch");
        pieces += 1;
        run(program.updates.go_on());
        assert_eq!(stage.worlds(), 0, "after piece {pieces}");
        assert_eq!(stage.live_release(), release("release-1"));
        for wish in SCHOOL {
            assert_eq!(stage.uses(wish.people[0]), format!("{}, old", wish.id));
            let key = format!("piece-{pieces}");
            assert!(stage.saves(wish.people[0], wish.id, &key));
        }
    }
    let calls = program.places.calls();
    assert!(!calls.contains(&"hold pages".to_owned()), "{calls:?}");
    assert_eq!(program.ends(), How::Switched);
    for wish in SCHOOL {
        for piece in 1..=pieces {
            let key = format!("piece-{piece}");
            assert!(stage.has(wish.people[0], wish.id, &key), "{key}");
        }
    }
    // The first ones came in at the start of the program, and then nobody was let in too early.
    for (release, gate) in program.pages.let_in.lock().unwrap().iter() {
        assert_eq!(*gate, Gate::Open, "{release}");
    }
}

/// The new version is the same wish of the same person, on the new release.
#[test]
fn a_new_version_keeps_what_the_old_one_was() {
    let family = Wish {
        parent: "carried",
        ..a_wish("child", &["pupil-5"], &[GOOD], None)
    };
    let stage = Stage::new(&[SCHOOL[0], family]);
    let before = ["carried", "child"].map(|id| stage.version(id));
    stage.updates();
    for old in &before {
        let new = stage.candidate(old.id.as_str()).unwrap();
        assert_ne!(new.version, old.id);
        let new = stage.version(new.version.as_str());
        let same = (&new.family, &new.author, &new.words, new.state, new.sharing);
        let was = (&old.family, &old.author, &old.words, old.state, old.sharing);
        assert_eq!(same, was);
        let (build, old_build) = (new.build.unwrap(), old.build.as_ref().unwrap());
        assert_eq!(build.release, release("release-2"));
        assert_eq!(build.check, old_build.check);
        assert_ne!(build.hash, old_build.hash);
    }
    let parent = stage.candidate("carried").unwrap().version;
    let child = stage.candidate("child").unwrap().version;
    assert_eq!(
        stage.version(child.as_str()).parent,
        wish(parent.as_str()),
        "it is built on the new version of its parent"
    );
}

/// An approval counts for one build. So the new code goes through the factory again, and until the owner
/// says yes its people have a machine of their own.
#[test]
fn a_shared_version_has_to_be_approved_again() {
    let stage = Stage::new(&[SCHOOL[0]]);
    stage.change_version("carried", |record| record.sharing = Sharing::Shared);
    let approval = yours_testkit::build::approved(&stage.version("carried")).unwrap();
    run(yours_core::ports::ledger::Ledger::approve(
        &*stage.ledger,
        &approval,
    ))
    .unwrap();
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        run(program.updates.go_on());
        if let Some(new) = stage.candidate("carried") {
            let sharing = stage.version(new.version.as_str()).sharing;
            assert_eq!(sharing, Sharing::Private, "its tests are not over");
        }
    }
    program.goes_on();
    let new = stage.candidate("carried").unwrap().version;
    assert_eq!(
        stage.version(new.as_str()).sharing,
        Sharing::Candidate,
        "nobody has approved this build"
    );
    assert_eq!(stage.version("carried").build, None);
    assert!(stage.check(&program));
}

/// The router reads it to tell them what happened. What it makes of it is in `told.rs`.
#[test]
fn the_ledger_knows_who_used_what_before_the_switch() {
    let stage = Stage::new(&SCHOOL);
    stage.updates();
    let used = stage.record().used_before;
    let who = yours_testkit::build::person("pupil-3");
    assert_eq!(used[&who].version, id("lost"));
    assert_eq!(used.len(), 4);
}
