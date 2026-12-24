//! What the owner sees of each version (`Updates::results`). It only reads.

use crate::stage::{BROKEN, GOOD, LOOKS_NEW, NEW, Program, Stage, Wish, a_wish, answer, not_seen};
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use yours_core::ports::versions::LastFailure;
use yours_core::version::OldVersionSafety::Unsafe;
use yours_core::version::{UpdateState, VersionResult};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_updates::run::{Now, Stands};

/// One of each kind. `child` is built on `bad`, so nothing can be built for it.
const SCHOOL: [Wish; 4] = [
    a_wish("bad", &["pupil-1"], &[BROKEN, BROKEN, BROKEN], Some(Unsafe)),
    Wish {
        parent: "bad",
        ..a_wish("child", &["pupil-2"], &[GOOD], Some(Unsafe))
    },
    a_wish("good", &["pupil-3"], &[GOOD], None),
    a_wish("steps", &["pupil-4"], &[BROKEN, LOOKS_NEW], Some(Unsafe)),
];

fn stands(stage: &Stage, program: &Program) -> Vec<Stands> {
    run(program.updates.results(&stage.record())).unwrap()
}

fn by_name(all: &[Stands]) -> BTreeMap<&str, (Option<VersionResult>, u8)> {
    let rows = all.iter();
    rows.map(|one| (one.version.as_str(), (one.result, one.tries)))
        .collect()
}

/// Goes on until the update is in this state. The answer is what the run said last.
fn until(stage: &Stage, program: &Program, state: UpdateState) -> Now {
    let mut now = Now::GoOn;
    while stage.record().state != state {
        assert_eq!(now, Now::GoOn, "it is never {state:?}");
        now = run(program.updates.go_on());
    }
    now
}

#[test]
fn nobody_knows_the_versions_before_the_new_app_is_tested() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    assert_eq!(stands(&stage, &program), []);
    until(&stage, &program, UpdateState::Copied);
    assert_eq!(stands(&stage, &program), []);

    until(&stage, &program, UpdateState::Migrated);
    let all = stands(&stage, &program);
    let names: Vec<_> = all.iter().map(|one| one.version.as_str()).collect();
    assert_eq!(names.len(), 4);
    let place = |name| names.iter().position(|one| *one == name);
    assert!(place("bad") < place("child"), "{names:?}");
    assert!(all.iter().all(|one| one.result.is_none() && one.tries == 0));
}

#[test]
fn it_says_how_each_one_came_through_and_why_not() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    let questions = program.questions();
    let expected = BTreeMap::from([
        ("bad", (Some(VersionResult::Failed), 3)),
        ("child", (Some(VersionResult::ParentFailed), 0)),
        ("good", (Some(VersionResult::Passed), 1)),
        ("steps", (Some(VersionResult::NeedsPerson), 2)),
    ]);
    let all = stands(&stage, &program);
    assert_eq!(by_name(&all), expected);
    for one in &all {
        let is_check = |why| matches!(why, &LastFailure::CheckFailed(_));
        assert!(one.failures.values().all(is_check), "{one:?}");
        // Every try that failed, and not only the last one.
        let failed: Vec<_> = one.failures.keys().copied().collect();
        let expected: &[u8] = match one.version.as_str() {
            "bad" => &[1, 2, 3],
            "steps" => &[1],
            _ => &[],
        };
        assert_eq!(failed, expected, "{one:?}");
    }

    let yes = answer(&questions[0], true);
    run(program.updates.owner_says(&yes)).unwrap();
    let all = stands(&stage, &program);
    let steps = by_name(&all)["steps"];
    assert_eq!(steps, (Some(VersionResult::Passed), 2));
}

/// Only what was compared to the end can say what it did not reach.
#[test]
fn it_says_what_the_comparison_did_not_reach() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    program.questions();
    for one in stands(&stage, &program) {
        let was_compared = ["good", "steps"].contains(&one.version.as_str());
        let expected = if was_compared {
            not_seen()
        } else {
            Default::default()
        };
        assert_eq!(one.not_seen, expected, "{}", one.version);
    }
}

/// Everybody has moved then, and the results are still about the versions that they came from.
#[test]
fn after_the_switch_it_says_the_same_until_it_is_cleared_up() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    let questions = program.questions();
    run(program.updates.owner_says(&answer(&questions[0], true))).unwrap();
    let before = stands(&stage, &program);
    until(&stage, &program, UpdateState::Done);
    assert_eq!(stage.live_release().as_str(), NEW);
    assert_eq!(stands(&stage, &program), before);
    // Also after a restart.
    assert_eq!(stands(&stage, &stage.program()), before);

    program.goes_on();
    assert!(stage.record().cleared_up);
    assert_eq!(stands(&stage, &program), []);
}

#[test]
fn a_stopped_update_has_none() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    program.questions();
    run(program.updates.stop("I changed my mind")).unwrap();
    assert_eq!(stage.record().state, UpdateState::Stopped);
    assert_eq!(stands(&stage, &program), []);
}

/// A piece can take many minutes, and the owner looks at the page meanwhile.
#[test]
fn it_answers_while_a_piece_is_running() {
    let stage = Stage::new(&SCHOOL);
    let program = stage.start(Places::hanging_at("one_try", Hangs::Before));
    run(program.updates.recover()).unwrap();
    stage.begins(&program);
    until(&stage, &program, UpdateState::Migrated);
    let mut works = pin!(program.updates.go_on());
    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(works.as_mut().poll(&mut context), Poll::Pending);
    let asked = stage.record();
    assert_eq!(stands(&stage, &program).len(), 4);
    assert_eq!(stage.record(), asked, "it has changed something");
}
