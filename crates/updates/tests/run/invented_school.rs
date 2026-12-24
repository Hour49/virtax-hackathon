//! The checks of wishes run in the invented school of the new release, and so do the owner's. Those of the owner that
//! only read, and everything else, have the copy of the live data (spec 05, "Which data a test has"). In the live
//! school of the stage, somebody has set one more task.
//!
//! The gate of the fake school is open, as that of the real one is: nobody has paused it.

use crate::stage::{
    BROKEN, Data, GOOD, How, NOT_NOW, NOT_REACHED, Now, Program, READS, Stage, TESTER, TYPES, Wish,
    a_wish, answer, first_step,
};
use yours_core::ports::versions::LastFailure;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, UpdateState, Verdict};
use yours_testkit::build::{family, person};
use yours_testkit::run;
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
fn each_test_has_its_data() {
    let child = Wish {
        parent: "steps",
        ..a_wish("words", &["pupil-2"], &[GOOD], None)
    };
    let stage = Stage::new(&[COUNTS, child]);
    stage.owner_also_reads();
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
            "the owner's check on main",
            "the owner's check on steps",
            "the owner's check on words",
            "the owner's reading check on main",
            "the owner's reading check on steps",
            "the owner's reading check on words",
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
            "the owner's reading check on main",
            "the owner's reading check on steps",
            "the owner's reading check on words",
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
        let now = run(program.updates.go_on());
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

/// Somebody has written the sentence that must not be there, or has used up the messages of a day. The owner's check
/// that types fails on such data, and the app is right.
#[test]
fn what_somebody_wrote_stops_no_update_and_no_version() {
    for on in ["main", "steps"] {
        let good = a_wish("steps", &["pupil-1"], &[GOOD, GOOD, GOOD], Some(Safe));
        let stage = Stage::new(&[good]);
        stage.owner_also_reads();
        *stage.owner_fails.lock().unwrap() = Some((TYPES, Data::LiveCopy, on));
        let program = stage.updates();
        assert!(stage.check(&program), "{on}: nobody gets the release");
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{on}");
        assert_eq!(count_tries(&stage), 1, "{on}: no other one is paid for");
    }
}

/// The look at the plain new app has the same rule. Otherwise "not now" would never end.
#[test]
fn nor_does_it_make_the_look_say_that_we_have_trouble() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[NOT_NOW], Some(Safe))]);
    stage.owner_also_reads();
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Migrated {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    // Since the plain new app has passed. So this is about the look alone.
    *stage.owner_fails.lock().unwrap() = Some((TYPES, Data::LiveCopy, "main"));
    program.goes_on_after_each_pause();
    assert!(program.looks() > 0);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// A database change can spoil old rows. The comparison takes that for what the release does, so only a check of the
/// owner that reads live data sees it. And a page can break only with the data of the new release. An old row can also
/// have fallen out of a long list. The page looks the same then, so the owner has to read where to look.
#[test]
fn a_reading_check_has_to_pass_on_both_data() {
    for (data, words) in [
        (Data::LiveCopy, "copy of the live data"),
        (Data::School, "invented school"),
    ] {
        let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
        stage.owner_also_reads();
        *stage.owner_fails.lock().unwrap() = Some((READS, data, "main"));
        let program = stage.program();
        stage.begins(&program);
        let How::Stopped { why } = program.ends() else {
            panic!("{data:?}: it was switched");
        };
        // Its number in the release, whatever else was asked on this data. The page is the one that it opened last.
        for part in [
            "the owner's check",
            "check 2, scene 1, step 2",
            "on /",
            words,
        ] {
            assert!(why.contains(part), "{data:?}, {part}: {why}");
        }
        assert_eq!(stage.uses("pupil-1"), "steps, old");

        let tries = &[GOOD, GOOD, GOOD];
        let stage = Stage::new(&[a_wish("steps", &["pupil-1"], tries, Some(Safe))]);
        stage.owner_also_reads();
        *stage.owner_fails.lock().unwrap() = Some((READS, data, "steps"));
        let program = stage.updates();
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, old", "{data:?}");
        assert_eq!(count_tries(&stage), 3, "{data:?}");
    }
}

/// Two wishes whose checks need a task that the live school does not have, and a third one.
fn with_two_that_nobody_has_seen() -> (Stage, Program) {
    let stage = Stage::new(&[
        a_wish("steps", &["pupil-1"], &[NOT_REACHED], Some(Safe)),
        a_wish("notes", &["pupil-2"], &[NOT_REACHED], Some(Safe)),
        a_wish("good", &["pupil-3"], &[GOOD], None),
    ]);
    let program = stage.program();
    stage.begins(&program);
    (stage, program)
}

/// Everything has passed, but no page of these wishes was opened with live data. So nothing goes live before the owner
/// has read it.
#[test]
fn a_wish_that_nobody_saw_with_live_data_waits_until_the_owner_has_read_it() {
    let (stage, program) = with_two_that_nobody_has_seen();
    let open = program.questions();
    let mut wishes: Vec<_> = open.iter().map(|one| one.version.as_str()).collect();
    wishes.sort_unstable();
    assert_eq!(wishes, ["notes", "steps"], "both at once");
    for wish in wishes {
        let new = stage.candidate(wish).unwrap();
        assert_eq!(new.not_seen.check_step, Some(first_step()));
        assert_eq!(new.found[&Part::Comparison], Verdict::Passed, "no fault");
    }
    for name in ["pupil-1", "pupil-2", "pupil-3"] {
        assert!(stage.uses(name).ends_with(", old"), "{name}");
    }
    // There is only something to read. A "no" would cost a try, and the next one has the same check.
    let no = run(program.updates.owner_says(&answer(&open[0], false)));
    assert!(no.is_err(), "{no:?}");
    assert_eq!(program.questions(), open);
    for one in &open {
        assert_eq!(run(program.updates.owner_says(&answer(one, true))), Ok(()));
    }
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "notes, new");
    assert_eq!(count_tries(&stage), 3, "reading it costs no try");
}

/// As with every question that has no answer.
#[test]
fn without_that_its_people_keep_the_old_version() {
    let (stage, program) = with_two_that_nobody_has_seen();
    assert_eq!(program.questions().len(), 2);
    assert_eq!(run(program.updates.go_without_the_owner()), Ok(()));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert_eq!(stage.uses("pupil-2"), "notes, old");
    assert_eq!(stage.uses("pupil-3"), "good, new");
}
