//! Somebody is on a version that has no build any more: they went back to it just while an update was
//! clearing up. It holds up nobody else.

use crate::stage::{GOOD, Now, Stage, Wish, a_wish, id};
use yours_core::choice::{Notice, WhyNot, after_the_update};
use yours_core::ports::fleet::{Fleet, Retire};
use yours_core::ports::live::LiveStore;
use yours_core::serves::World;
use yours_core::version::UpdateState;
use yours_testkit::build::person;
use yours_testkit::run;

const SCHOOL: [Wish; 2] = [
    a_wish("steps", &["pupil-1"], &[GOOD], None),
    a_wish("good", &["pupil-2"], &[GOOD], None),
];

/// Its machines and its clean point are gone, and the row stays without a build.
fn loses_its_build(stage: &Stage, name: &str) {
    run(stage.fleet.retire(&Retire::Version(id(name)))).unwrap();
    assert_eq!(stage.version(name).build, None);
}

#[test]
fn a_person_on_it_gets_the_main_app_and_is_told() {
    let stage = Stage::new(&SCHOOL);
    loses_its_build(&stage, "steps");
    let before = stage.version("steps");
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "main");
    assert_eq!(stage.uses("pupil-2"), "good, new");
    assert!(stage.has("pupil-1", "steps", "kept"), "a record is lost");
    assert_eq!(stage.version("steps"), before, "the wish itself is kept");

    let orders = stage.builds.orders();
    assert_eq!(orders.len(), 1, "nothing can be built from it");
    assert_eq!(orders[0].old.id, id("good"));
    let told = |name| {
        let who = person(name);
        let access = run(stage.live.access(&World::Live, &who)).unwrap().unwrap();
        after_the_update(&who, &access, &stage.live_release(), &[stage.record()])
    };
    assert_eq!(
        told("pupil-1"),
        Some(Notice::VersionLeftBehind(WhyNot::NotSure))
    );
    assert_eq!(told("pupil-2"), Some(Notice::VersionCameAlong));
}

/// Until the switch nobody is moved, and the owner sees how the other versions stand.
#[test]
fn the_owner_still_sees_the_other_versions() {
    let stage = Stage::new(&SCHOOL);
    loses_its_build(&stage, "steps");
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
        assert_eq!(stage.uses("pupil-1"), "steps, old");
        let stands = run(program.updates.results(&stage.record())).unwrap();
        assert!(stands.iter().all(|one| one.version == id("good")));
    }
}

/// It is lost after the tests, in the last moment before the switch.
#[test]
fn it_can_happen_while_the_update_is_going_on() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::VersionsTested {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    loses_its_build(&stage, "steps");
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "main");
    assert_eq!(stage.uses("pupil-2"), "good, new");
}

/// This can't happen: what a version is built on never goes before it. So the ledger is damaged, and
/// nobody is moved because of it.
#[test]
fn a_version_whose_parent_has_no_build_is_no_such_case() {
    let child = Wish {
        parent: "steps",
        ..a_wish("child", &["pupil-3"], &[GOOD], None)
    };
    let stage = Stage::new(&[SCHOOL[0], child]);
    loses_its_build(&stage, "steps");
    let program = stage.program();
    stage.begins(&program);
    for _ in 0..3 {
        assert!(program.why_not_now().contains("steps"));
    }
    assert_eq!(stage.uses("pupil-3"), "child, old");
}
