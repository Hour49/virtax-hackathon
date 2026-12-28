//! More about a check that has to fail without the wish (`tests/run/proves.rs`): which check is asked, and what
//! counts as an answer.

use crate::outside::until_it_ends;
use crate::stage::{
    GOOD, LOOKS_NEW, NEW, Now, Program, Stage, Wish, a_wish, answer, is_missing, our_failure,
};
use yours_core::formats::check::{Check, FailureReason};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::versions::{CheckError, CheckRun, LastFailure};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, Verdict};
use yours_testkit::answers::check_run;
use yours_testkit::build::{person, release, version};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::plan::MOST_ROUNDS;

/// Only the check of the new version is about this person.
const NEW_TESTER: &str = "pupil-5";

fn change_check(stage: &Stage, id: &str, change: impl FnOnce(&mut serde_json::Value)) {
    stage.change_version(id, |record| {
        let build = record.build.as_mut().unwrap();
        let mut check = serde_json::to_value(&build.check).unwrap();
        change(&mut check);
        build.check = serde_json::from_value(check).unwrap();
    });
}

fn is_built(stage: &Stage, program: &Program) -> String {
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage.candidate("steps").unwrap().version.to_string()
}

fn passes(check: &Check) -> Result<CheckRun, CheckError> {
    Ok(check_run(check, &[]).unwrap())
}

/// With renamed labels, the new version has another check than the old one. The old one looks for labels that the
/// new app has nowhere, so it always fails there, and that would count as a proof.
#[test]
fn it_is_the_check_of_the_new_version_and_not_of_the_old_one() {
    fn only_the_old_one_fails(check: &Check) -> Result<CheckRun, CheckError> {
        if check.scenes.as_slice()[0].person == person(NEW_TESTER) {
            passes(check)
        } else {
            is_missing(check)
        }
    }
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], Some(Unsafe))]);
    *stage.without.lock().unwrap() = only_the_old_one_fails;
    let program = stage.program();
    stage.begins(&program);
    let new = is_built(&stage, &program);
    change_check(&stage, &new, |check| {
        check["scenes"][0]["as"] = NEW_TESTER.into();
    });
    assert_eq!(program.questions().len(), 1);
    let found = stage.candidate("steps").unwrap().found;
    assert_eq!(found[&Part::OwnCheck], Verdict::LooksDifferent);
}

/// The silence came after the answer, so it can't be the reason for it.
#[test]
fn what_failed_before_a_step_without_an_answer_counts() {
    fn missing_and_then_silent(check: &Check) -> Result<CheckRun, CheckError> {
        let fails = [
            (1, 2, FailureReason::ExpectationFailed),
            (2, 1, FailureReason::RequestFailed),
        ];
        Ok(check_run(check, &fails).unwrap())
    }
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], Some(Unsafe))]);
    change_check(&stage, "steps", |check| {
        let again = check["scenes"][0].clone();
        check["scenes"].as_array_mut().unwrap().push(again);
    });
    *stage.without.lock().unwrap() = missing_and_then_silent;
    stage.updates();
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// The owner reads later why it was left behind. If a page differs too, that belongs to it. The row doesn't say if it was only
/// a list that is read in pieces, so the sentence names both.
#[test]
fn a_no_says_all_that_the_owner_was_asked_about() {
    for (makes, expected) in [
        (
            GOOD,
            "its check does not show whether it works, and the owner left it behind",
        ),
        (
            LOOKS_NEW,
            "its check does not show whether it works, a page looks different from before or a list is read in \
             smaller pieces, and the owner left it behind",
        ),
    ] {
        let tries: &'static [&'static str] = vec![makes].leak();
        let stage = Stage::new(&[a_wish("steps", &["pupil-1"], tries, Some(Safe))]);
        *stage.without.lock().unwrap() = passes;
        let program = stage.program();
        stage.begins(&program);
        let question = program.questions().remove(0);
        run(program.updates.owner_says(&answer(&question, false))).unwrap();
        let failures = &stage.record().versions[&question.version].failures;
        let Some(LastFailure::OtherTest { why }) = failures.get(&1) else {
            panic!("{failures:?}");
        };
        assert_eq!(why, expected);
    }
}

/// Our database is away for a moment, again and again, and there again when we look. Only the plain new app ran in
/// that world, so the version can't have caused it, and keeps all its rounds.
#[test]
fn short_failures_of_ours_cost_no_round() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], Some(Safe))]);
    let program = stage.program();
    stage.begins(&program);
    is_built(&stage, &program);
    *stage.without.lock().unwrap() = |_| Err(our_failure());
    for _ in 0..2 * MOST_ROUNDS {
        program.why_not_now();
        assert_eq!(stage.rounds("steps"), 0);
    }
    *stage.without.lock().unwrap() = is_missing;
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// Then a version ran there, and it could do that for ever.
#[test]
fn on_another_wish_a_short_failure_of_ours_costs_a_round() {
    let on_top = Wish {
        parent: "good",
        ..a_wish("steps", &["pupil-1"], &[GOOD], Some(Safe))
    };
    let stage = Stage::new(&[a_wish("good", &["pupil-2"], &[GOOD], Some(Safe)), on_top]);
    let program = stage.program();
    stage.begins(&program);
    is_built(&stage, &program);
    *stage.without.lock().unwrap() = |_| Err(our_failure());
    program.why_not_now();
    assert_eq!(stage.rounds("steps"), 1);
    *stage.without.lock().unwrap() = is_missing;
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// The answer counts wherever the program ends, and a no brings no other try after a restart either.
#[test]
fn an_end_at_any_place_changes_nothing_about_the_question_and_its_answer() {
    for (is_fine, to) in [(true, "steps, new"), (false, "main")] {
        let mut switched = 0;
        for place in 1.. {
            let tries = &[GOOD, GOOD, GOOD];
            let stage = Stage::new(&[a_wish("steps", &["pupil-1"], tries, Some(Unsafe))]);
            *stage.without.lock().unwrap() = passes;
            let program = stage.start(Places::ending_at(place));
            until_it_ends(async {
                if program.updates.recover().await.is_ok() {
                    let _ = program.updates.begin(&release(NEW)).await;
                }
            });
            let mut now = Some(Now::GoOn);
            while now == Some(Now::GoOn) {
                now = until_it_ends(program.updates.go_on());
            }
            if let Some(Now::WaitsForOwner(asked)) = now {
                until_it_ends(program.updates.owner_says(&answer(&asked[0], is_fine)));
                program.goes_as_far_as_it_can();
            }
            if program.places.passed() < place {
                break;
            }
            if run(Ledger::updates(&*stage.ledger)).unwrap().is_empty() {
                continue;
            }
            let program = stage.program_after_a_crash();
            if let Now::WaitsForOwner(asked) = program.goes_on() {
                run(program.updates.owner_says(&answer(&asked[0], is_fine))).unwrap();
                assert_eq!(program.goes_on(), Now::NoUpdate, "place {place}");
            }
            if stage.check(&program) {
                assert_eq!(stage.uses("pupil-1"), to, "place {place}");
                let row = &stage.record().versions[&version("steps")];
                assert_eq!(row.tries.as_ref().unwrap().number, 1, "place {place}");
                switched += 1;
            }
        }
        assert!(switched > 0, "it was never switched");
    }
}
