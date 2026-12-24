//! The checks of wishes run in the invented school of the new release, and everything else in the copy of the live
//! data (spec 05, "Which data a test has"). In the live school of the stage, somebody has set one more task.
//!
//! The gate of the fake school is open, as that of the real one is: nobody has paused it.

use crate::stage::{BROKEN, Data, GOOD, Now, Stage, TESTER, Wish, a_wish};
use yours_core::ports::versions::LastFailure;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, Verdict};
use yours_testkit::build::{family, person};
use yours_testkit::school::School;

const COUNTS: Wish = a_wish("steps", &["pupil-1"], &[GOOD, GOOD, GOOD], Some(Unsafe));

fn count_tries(stage: &Stage) -> usize {
    stage.builds.orders().len()
}

/// Its check says how many tasks there are, and it is right about the school that it was frozen on. The old version
/// counts as unsafe, because its test runs the same check on the live data. So its person would get the main app.
#[test]
fn a_task_of_somebody_else_takes_no_wish_away() {
    let stage = Stage::new(&[COUNTS]);
    stage.counts.lock().unwrap().insert(family("steps"));
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(count_tries(&stage), 1, "no other one is paid for");
}

/// The same for a wish that somebody has built on it: an update asks the check of the parent there, too.
#[test]
fn nor_the_wish_that_is_built_on_it() {
    let child = Wish {
        parent: "steps",
        ..a_wish("words", &["pupil-2"], &[GOOD, GOOD, GOOD], Some(Unsafe))
    };
    let stage = Stage::new(&[COUNTS, child]);
    stage.counts.lock().unwrap().insert(family("steps"));
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-2"), "words, new");
    assert_eq!(count_tries(&stage), 2, "one for each");
}

#[test]
fn only_the_checks_of_wishes_have_the_invented_school() {
    let child = Wish {
        parent: "steps",
        ..a_wish("words", &["pupil-2"], &[GOOD], None)
    };
    let stage = Stage::new(&[COUNTS, child]);
    let program = stage.updates();
    assert!(stage.check(&program));
    let found = stage.asked_on.lock().unwrap().clone();
    let on = |data| {
        let its = found.iter().filter(move |(_, its)| *its == data);
        let mut its: Vec<_> = its.map(|(what, _)| what.as_str()).collect();
        its.sort_unstable();
        its.dedup();
        its
    };
    assert_eq!(
        on(Data::School),
        [
            "check of steps on steps",
            "check of steps on words",
            "check of steps without it, in main",
            "check of words on words",
            "check of words without it, in steps",
        ]
    );
    assert_eq!(
        on(Data::LiveCopy),
        [
            "comparison of steps with main",
            "comparison of words with steps",
            "records of pupil-1 in steps",
            "records of pupil-2 in words",
            "the new app with itself",
            "the owner's check on main",
            "the owner's check on steps",
            "the owner's check on words",
        ]
    );
}

/// The check needs only the people of the invented school. The comparison still plays its steps on the live data, so
/// there the version stays unsure.
#[test]
fn a_check_does_not_need_its_people_in_the_live_school() {
    let mut school = School::invented();
    school.people.retain(|one| one.id != person(TESTER));
    let wish = a_wish("steps", &["pupil-1"], &[GOOD], Some(Safe));
    let stage = Stage::in_school(school, &[wish]);
    let program = stage.program();
    stage.begins(&program);
    let mut found = None;
    loop {
        let now = yours_testkit::run(program.updates.go_on());
        found = stage.candidate("steps").map(|one| one.found).or(found);
        match now {
            Now::GoOn | Now::Over { .. } => {}
            Now::NoUpdate => break,
            other @ (Now::NotNow { .. } | Now::WaitsForOwner(_)) => panic!("{other:?}"),
        }
    }
    let found = found.unwrap();
    assert_eq!(found.get(&Part::OwnCheck), Some(&Verdict::Passed));
    assert_ne!(found.get(&Part::Comparison), Some(&Verdict::Passed));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// A version that is really broken fails there as well, and the next try hears why.
#[test]
fn a_broken_version_still_fails_its_check() {
    let tries = &[BROKEN, GOOD];
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], tries, Some(Safe))]);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let heard = stage.builds.orders()[1].last_failure.clone();
    assert!(
        matches!(heard, Some(LastFailure::CheckFailed(_))),
        "{heard:?}"
    );
}
