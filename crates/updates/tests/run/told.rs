//! What people hear after a real run of the update. `choice::after_the_update` reads what the run has
//! stored, so this shows that the two fit together, also when the update is cleared up.

use crate::stage::{BROKEN, GOOD, LOOKS_NEW, LOSES, NOT_COMPARED, Now, Stage, Wish, a_wish};
use yours_core::choice::{Notice, WhyNot, after_the_update};
use yours_core::ports::live::LiveStore;
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_testkit::build::person;
use yours_testkit::run;

fn told(stage: &Stage, name: &str) -> Option<Notice> {
    let who = person(name);
    let access = run(stage.live.access(&World::Live, &who)).unwrap().unwrap();
    let updates = [stage.record()];
    after_the_update(&who, &access, &stage.live_release(), &updates)
}

/// The whole update. If a page looks different, the owner goes on without an answer.
fn updates(stage: &Stage) {
    let program = stage.program();
    stage.begins(&program);
    if let Now::WaitsForOwner(_) = program.goes_on() {
        run(program.updates.go_without_the_owner()).unwrap();
        assert_eq!(program.goes_on(), Now::NoUpdate);
    }
    assert!(stage.check(&program));
}

#[test]
fn everybody_hears_what_happened_to_their_version_and_why() {
    let child = Wish {
        parent: "lost",
        ..a_wish("child", &["pupil-4"], &[GOOD], Some(Safe))
    };
    let stage = Stage::new(&[
        a_wish("carried", &["pupil-1"], &[GOOD], None),
        a_wish("rebuilt", &["pupil-2"], &[BROKEN, GOOD], None),
        a_wish("lost", &["pupil-3"], &[BROKEN; 3], Some(Unsafe)),
        child,
        a_wish("kept", &["pupil-5"], &[BROKEN; 3], Some(Safe)),
        a_wish("odd", &["teacher-1"], &[NOT_COMPARED], Some(Safe)),
        a_wish("forgets", &["parent-1"], &[LOSES; 3], Some(Safe)),
    ]);
    updates(&stage);
    let stays = |why| Some(Notice::OldVersionStays(why));
    for (name, notice) in [
        ("pupil-1", Some(Notice::VersionCameAlong)),
        ("pupil-2", Some(Notice::VersionCameAlong)),
        (
            "pupil-3",
            Some(Notice::VersionLeftBehind(WhyNot::DidNotWork)),
        ),
        ("pupil-4", stays(WhyNot::BuiltOnAnother)),
        ("pupil-5", stays(WhyNot::DidNotWork)),
        ("teacher-1", stays(WhyNot::NotSure)),
        ("parent-1", stays(WhyNot::DidNotWork)),
        // Used no version, so there is nothing to say about one.
        ("teacher-2", None),
    ] {
        assert_eq!(told(&stage, name), notice, "{name}");
    }
}

#[test]
fn without_the_owners_answer_people_hear_that_a_page_looks_different() {
    let why = WhyNot::LooksDifferent;
    for (old, notice) in [
        (Safe, Notice::OldVersionStays(why)),
        (Unsafe, Notice::VersionLeftBehind(why)),
    ] {
        let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[LOOKS_NEW], Some(old))]);
        updates(&stage);
        assert_eq!(told(&stage, "pupil-1"), Some(notice));
    }
}
