//! More about somebody who saves during the tests (`tests/run/saves_since.rs`).

use crate::stage::{GOOD, How, LATE, LOOKS_NEW, LOSES_LATE, Now, Program, Stage, Wish, a_wish};
use std::sync::atomic::Ordering;
use yours_core::ports::ledger::Ledger;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Try, UpdateState};
use yours_testkit::build::version;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;

/// Everything of these wishes was tested once.
fn tested(stage: &Stage, wishes: &[Wish]) -> Program {
    let program = stage.program();
    stage.begins(&program);
    let is_tested = |wish: &Wish| {
        let new = stage.candidate(wish.id);
        new.is_some_and(|new| new.records_of.len() == wish.people.len())
    };
    while !wishes.iter().all(is_tested) {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    program
}

/// A program from before this was written down has tested them. Nobody knows what they had in the copy.
#[test]
fn whoever_was_tested_by_an_older_program_is_tested_again() {
    let wishes = [a_wish("steps", &["pupil-1"], &[GOOD], None)];
    let stage = Stage::new(&wishes);
    let program = tested(&stage, &wishes);
    let was = stage.record();
    let mut older = was.clone();
    let row = older.versions.get_mut(&version("steps")).unwrap();
    let Some(Try::Built(new)) = row.tries.as_mut().map(|tries| &mut tries.last) else {
        panic!("it is built");
    };
    assert_eq!(new.had_in_the_copy.len(), 1);
    new.had_in_the_copy.clear();
    run(stage.ledger.replace_update(Some(&was), &older)).unwrap();
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.in_the_copies("pupil-1").len(), 2);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// The first copy is gone by then, and the test of the old version needs worlds too.
#[test]
fn an_old_version_is_tested_in_the_newest_copy() {
    for (old, to) in [(Safe, "steps, old"), (Unsafe, "main")] {
        let wishes = [a_wish("steps", &["pupil-1"], &[LOSES_LATE; 3], Some(old))];
        let stage = Stage::new(&wishes);
        stage.old_tests_have_worlds.store(true, Ordering::SeqCst);
        let program = tested(&stage, &wishes);
        assert!(stage.saves("pupil-1", "steps", LATE));
        assert_eq!(program.ends(), How::Switched);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), to);
    }
}

/// They said "go on without an answer". What comes of the next try waits for nobody then.
#[test]
fn after_go_on_without_an_answer_nobody_is_asked_about_a_later_try() {
    let wishes = [
        a_wish("asks", &["pupil-2"], &[LOOKS_NEW], Some(Safe)),
        a_wish("steps", &["pupil-1"], &[LOSES_LATE, LOOKS_NEW], Some(Safe)),
    ];
    let stage = Stage::new(&wishes);
    let program = tested(&stage, &wishes);
    assert_eq!(program.questions().len(), 1);
    assert!(stage.saves("pupil-1", "steps", LATE));
    assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
    while stage.record().state == UpdateState::Migrated {
        let all = run(program.updates.results(&stage.record())).unwrap();
        assert!(all.iter().all(|one| one.asks.is_none()), "{all:?}");
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert_eq!(stage.uses("pupil-2"), "asks, old");
}

/// The answer is kept, but the tests are not over: what nobody could look for may be a save.
#[test]
fn go_on_without_an_answer_skips_no_look_that_failed() {
    let wishes = [
        a_wish("asks", &["pupil-2"], &[LOOKS_NEW], Some(Safe)),
        a_wish("steps", &["pupil-1"], &[LOSES_LATE, GOOD], None),
    ];
    let stage = Stage::new(&wishes);
    let program = tested(&stage, &wishes);
    program.questions();
    assert!(stage.saves("pupil-1", "steps", LATE));
    stage.live.faults.next(LiveCall::Record, LiveFault::Fails);
    assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
    assert_eq!(stage.live.faults.left(), 0);
    assert_eq!(stage.record().state, UpdateState::Migrated);
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.in_the_copies("pupil-1").len(), 3);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "asks, old");
}
