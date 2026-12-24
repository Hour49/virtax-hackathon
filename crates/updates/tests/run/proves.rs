//! The check of a wish has to fail in the new app without the wish. Otherwise its pass on the rebuilt version
//! proves nothing (spec 05, "Does the check still prove something?").

use crate::stage::{
    BROKEN, GOOD, LOOKS_NEW, Now, Program, Stage, Wish, Without, a_wish, answer, is_missing,
    no_answer, not_typed, our_failure,
};
use std::sync::atomic::Ordering;
use yours_core::choice::{Notice, WhyNot, after_the_update};
use yours_core::formats::check::{Check, FailureReason};
use yours_core::ports::live::LiveStore;
use yours_core::ports::versions::{CheckError, CheckRun, LastFailure, VisitError};
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{OldVersionSafety, Part, UpdateState, Verdict};
use yours_testkit::answers::check_run;
use yours_testkit::build::person;
use yours_testkit::run;
use yours_updates::plan::MOST_ROUNDS;

const WITHOUT: &str = "check of steps without it, in main";

/// Every try makes good code, so nothing but the question here can keep it from its people.
const fn steps(old: OldVersionSafety) -> [Wish; 2] {
    [
        a_wish("steps", &["pupil-1"], &[GOOD, GOOD, GOOD], Some(old)),
        a_wish("good", &["pupil-2"], &[GOOD], None),
    ]
}

/// The check of `steps` ends like this without the wish, and that of any other wish fails as it should.
fn begun(wishes: &[Wish], without: Without) -> (Stage, Program) {
    let stage = Stage::new(wishes);
    // Two checks that are the same can't be told apart, so this one is about somebody else.
    stage.change_version("steps", |record| {
        let build = record.build.as_mut().unwrap();
        let mut check = serde_json::to_value(&build.check).unwrap();
        check["scenes"][0]["as"] = STEPS_TESTER.into();
        build.check = serde_json::from_value(check).unwrap();
    });
    *stage.without.lock().unwrap() = without;
    let program = stage.program();
    stage.begins(&program);
    (stage, program)
}

const STEPS_TESTER: &str = "pupil-5";

fn only_steps(check: &Check, fails: &[(u64, u64, FailureReason)]) -> Result<CheckRun, CheckError> {
    if check.scenes.as_slice()[0].person == person(STEPS_TESTER) {
        Ok(check_run(check, fails).unwrap())
    } else {
        is_missing(check)
    }
}

/// The release does it by itself now, or the check has nothing left to look for.
fn passes(check: &Check) -> Result<CheckRun, CheckError> {
    only_steps(check, &[])
}

fn own_check(stage: &Stage) -> Option<Verdict> {
    let found = stage.candidate("steps")?.found;
    found.get(&Part::OwnCheck).copied()
}

fn tries(stage: &Stage) -> usize {
    let orders = stage.builds.orders().into_iter();
    orders
        .filter(|order| order.old.id.as_str() == "steps")
        .count()
}

/// Nobody is moved before somebody has said yes, and a restart asks the same again and tests nothing twice.
#[test]
fn a_check_that_passes_without_the_wish_is_a_question_for_the_owner() {
    let (stage, program) = begun(&steps(Unsafe), passes);
    let questions = program.questions();
    assert_eq!(questions.len(), 1, "the other wish is no question");
    assert_eq!(questions[0].version.as_str(), "steps");
    assert_eq!(own_check(&stage), Some(Verdict::LooksDifferent));
    assert_eq!(stage.record().state, UpdateState::Migrated);
    assert_eq!(stage.uses("pupil-1"), "steps, old");

    let asked = stage.asked().len();
    let program = stage.program();
    assert_eq!(program.questions(), questions);
    assert_eq!(stage.asked().len(), asked, "nothing is tested again");

    let yes = answer(&questions[0], true);
    assert_eq!(run(program.updates.owner_says(&yes)), Ok(()));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.uses("pupil-2"), "good, new");
    assert_eq!(tries(&stage), 1);
}

/// All else is tested before the question, so one answer is enough.
#[test]
fn the_owner_is_asked_once_when_a_page_looks_different_too() {
    let wishes = [a_wish("steps", &["pupil-1"], &[LOOKS_NEW], Some(Safe))];
    let (stage, program) = begun(&wishes, passes);
    let question = program.questions().remove(0);
    let found = stage.candidate("steps").unwrap().found;
    assert_eq!(found[&Part::OwnCheck], Verdict::LooksDifferent);
    assert_eq!(found[&Part::Comparison], Verdict::LooksDifferent);
    run(program.updates.owner_says(&answer(&question, true))).unwrap();
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// Another build has the same check, and the same release would pass it. So a "no" pays for no other try.
#[test]
fn a_no_ends_it_without_another_try() {
    for (old, to) in [(Safe, "steps, old"), (Unsafe, "main")] {
        let (stage, program) = begun(&steps(old), passes);
        let question = program.questions().remove(0);
        run(program.updates.owner_says(&answer(&question, false))).unwrap();
        let failures = &stage.record().versions[&question.version].failures;
        let Some(LastFailure::OtherTest { why }) = failures.get(&1) else {
            panic!("{failures:?}");
        };
        assert!(!why.contains("looks different"), "no page does: {why}");
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(tries(&stage), 1);
        assert_eq!(stage.uses("pupil-1"), to);
        assert_eq!(stage.uses("pupil-2"), "good, new");
        // The row stays, so the wish is not lost.
        assert_eq!(stage.version("steps").cannot_start, old == Unsafe);
    }
}

/// As for every question. The person hears that we could not test it completely, which is true.
#[test]
fn without_an_answer_nobody_goes_to_a_version_that_nothing_proves() {
    for (old, to) in [(Safe, "steps, old"), (Unsafe, "main")] {
        let (stage, program) = begun(&steps(old), passes);
        program.questions();
        run(program.updates.go_without_the_owner()).unwrap();
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), to);

        let who = person("pupil-1");
        let access = run(stage.live.access(&World::Live, &who)).unwrap().unwrap();
        let updates = [stage.record()];
        let told = after_the_update(&who, &access, &stage.live_release(), &updates);
        let expected = match old {
            Safe => Notice::OldVersionStays(WhyNot::NotSure),
            Unsafe => Notice::VersionLeftBehind(WhyNot::NotSure),
        };
        assert_eq!(told, Some(expected));
    }
}

/// The rule of the first build (`CheckRun::without_the_wish`), and no second one: an expectation has to fail, or
/// has to be out of reach because its link or field is missing.
#[test]
fn it_is_the_same_rule_as_when_the_wish_was_built() {
    fn no_link(check: &Check) -> Result<CheckRun, CheckError> {
        only_steps(check, &[(1, 1, FailureReason::NotFound)])
    }
    fn found_twice(check: &Check) -> Result<CheckRun, CheckError> {
        only_steps(check, &[(1, 1, FailureReason::AmbiguousTarget)])
    }
    fn not_a_choice(check: &Check) -> Result<CheckRun, CheckError> {
        only_steps(check, &[(1, 1, FailureReason::InvalidFieldValue)])
    }
    for without in [is_missing as Without, no_link] {
        let (stage, program) = begun(&steps(Unsafe), without);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert_eq!(stage.uses("pupil-1"), "steps, new");
        assert_eq!(stage.times_asked(WITHOUT), 1);
    }
    for without in [found_twice as Without, not_a_choice] {
        let (stage, program) = begun(&steps(Unsafe), without);
        assert_eq!(program.questions().len(), 1);
        assert_eq!(own_check(&stage), Some(Verdict::LooksDifferent));
    }
}

fn silent(check: &Check) -> Result<CheckRun, CheckError> {
    only_steps(check, &[(1, 1, FailureReason::RequestFailed)])
}

/// The save in the first scene got no answer, and the second scene misses what it would have saved. That the
/// expectation fails there says nothing about the wish.
fn silent_and_then_missing(check: &Check) -> Result<CheckRun, CheckError> {
    let mut run = silent(check)?;
    run.steps[1] = is_missing(check)?.steps[1].clone();
    Ok(run)
}

fn cut_off(check: &Check) -> Result<CheckRun, CheckError> {
    let mut run = is_missing(check)?;
    run.steps.remove(0);
    Ok(run)
}

fn cannot_be_used(_: &Check) -> Result<CheckRun, CheckError> {
    let why = "nobody can use it here".to_owned();
    Err(CheckError::BadCheck { why })
}

const NO_ANSWER: [(&str, Without); 7] = [
    ("silent", silent),
    ("silent, then missing", silent_and_then_missing),
    ("cut off", cut_off),
    ("cannot be used", cannot_be_used),
    ("cannot be typed", |_| Err(not_typed())),
    ("hangs up", |_| Err(no_answer())),
    ("gone", |_| Err(VisitError::NotATest.into())),
];

/// It never passes, and never holds up the update. It is not the code of the version that said nothing, so no
/// try fails, also not when the same step is silent twice.
#[test]
fn without_a_clear_answer_it_never_passes_and_costs_no_try() {
    for (name, without) in NO_ANSWER {
        let (stage, program) = begun(&[steps(Safe)[0]], without);
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, old", "{name}");
        assert_eq!(tries(&stage), 1, "{name}");
        assert_eq!(own_check(&stage), Some(Verdict::Unsure), "{name}");
        let record = stage.record();
        let row = &record.versions[&crate::stage::id("steps")];
        assert_eq!(row.failures, [].into(), "{name}");
        assert_eq!(stage.times_asked(WITHOUT), usize::from(MOST_ROUNDS));
    }
}

#[test]
fn a_clear_answer_in_a_later_round_counts() {
    for (name, without) in NO_ANSWER {
        for (later, asks) in [(is_missing as Without, false), (passes, true)] {
            let (stage, program) = begun(&[steps(Unsafe)[0]], without);
            while own_check(&stage).is_none() {
                assert_eq!(run(program.updates.go_on()), Now::GoOn, "{name}");
            }
            assert_eq!(own_check(&stage), Some(Verdict::Unsure), "{name}");
            *stage.without.lock().unwrap() = later;
            match program.goes_on() {
                Now::NoUpdate => assert!(!asks, "{name}"),
                Now::WaitsForOwner(_) => assert!(asks, "{name}"),
                other @ (Now::GoOn | Now::NotNow { .. } | Now::Over { .. }) => {
                    panic!("{name}: {other:?}")
                }
            }
            let to = if asks { "steps, old" } else { "steps, new" };
            assert_eq!(stage.uses("pupil-1"), to, "{name}");
        }
    }
}

/// Our database is away. That costs nobody anything, however long it lasts, as in every other test.
#[test]
fn a_failure_of_ours_gives_the_round_back() {
    let (stage, program) = begun(&[steps(Unsafe)[0]], |_| Err(our_failure()));
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage.trouble.main_app.store(true, Ordering::SeqCst);
    for _ in 0..2 * MOST_ROUNDS {
        program.why_not_now();
        assert_eq!(stage.rounds("steps"), 0);
        assert_eq!(own_check(&stage), None, "nothing was found out");
    }
    stage.trouble.main_app.store(false, Ordering::SeqCst);
    *stage.without.lock().unwrap() = is_missing;
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(tries(&stage), 1);
}

/// "Without the wish" is the new version that it is built on, and not the main app: a wish that only passes
/// because of its parent proves nothing either.
#[test]
fn a_wish_on_another_wish_is_asked_in_the_new_version_of_that_one() {
    let on_top = Wish {
        parent: "good",
        ..steps(Safe)[0]
    };
    let (stage, program) = begun(&[steps(Safe)[1], on_top], passes);
    assert_eq!(program.questions().len(), 1);
    assert_eq!(stage.times_asked("check of steps without it, in good"), 1);
    assert_eq!(stage.times_asked(WITHOUT), 0);
}

/// It costs a world, so a try that does not pass its own check is not asked.
#[test]
fn only_a_check_that_passed_is_asked_without_the_wish() {
    let wishes = [a_wish("steps", &["pupil-1"], &[BROKEN, GOOD], None)];
    let (stage, program) = begun(&wishes, is_missing);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.times_asked("check of steps on steps"), 2);
    assert_eq!(stage.times_asked(WITHOUT), 1);
}
