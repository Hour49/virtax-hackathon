//! The tests of an update run in a copy of the live data, so what a page shows there is about real people.
//! None of it is stored, and the next try, which may ask an AI, never gets it.

use crate::silent::{MISSING, before_its_tests, shows};
use crate::stage::{Now, Program, Stage};
use yours_core::formats::check::Failure;
use yours_core::formats::check::FailureReason::{self, ExpectationFailed, RequestFailed};
use yours_core::ports::updates::Compared;
use yours_core::ports::versions::{CheckRun, LastFailure, StepRun};
use yours_core::version::Verdict;
use yours_testkit::run;

const TEXT: &str = "Dear Ana, your mother called";

/// The second step fails, on a page of a real person.
fn on_a_page_of_somebody(stage: &Stage, reason: FailureReason) -> CheckRun {
    on(stage, "/messages?about=Ana&next=/a?b", reason)
}

fn on(stage: &Stage, path: &str, reason: FailureReason) -> CheckRun {
    let mut run = shows(stage, &[(2, reason)]);
    let StepRun::Failed(failure) = &mut run.steps[1] else {
        panic!("{run:?}");
    };
    failure.observed.path = path.to_owned().try_into().unwrap();
    failure.observed.text = TEXT.to_owned();
    failure.observed.truncated = true;
    run
}

fn round(stage: &Stage, program: &Program, runs: Vec<CheckRun>) {
    for run in runs {
        stage.checks.shows.next((), run);
    }
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    assert_eq!(stage.checks.shows.left(), 0);
    let stored = serde_json::to_string(&stage.record()).unwrap();
    for text in ["Ana", "mother", "about="] {
        assert!(!stored.contains(text), "{text} in {stored}");
    }
}

/// The step, the reason and the page stay.
fn what_may_be_told(stage: &Stage, reason: FailureReason) -> Failure {
    let mut run = shows(stage, &[(2, reason)]);
    let StepRun::Failed(mut failure) = run.steps.remove(1) else {
        panic!("{run:?}");
    };
    failure.observed.path = "/messages".to_owned().try_into().unwrap();
    failure.observed.text = String::new();
    failure
}

fn next_try_hears(stage: &Stage, program: &Program, expected: Failure) {
    assert_eq!(program.goes_on(), Now::NoUpdate);
    let heard = stage.builds.orders()[1].last_failure.clone();
    assert_eq!(heard, Some(LastFailure::CheckFailed(expected)));
}

#[test]
fn a_failed_check_gives_no_text_of_a_page_away() {
    let (stage, program) = before_its_tests();
    let expected = what_may_be_told(&stage, ExpectationFailed);
    let run = on_a_page_of_somebody(&stage, ExpectationFailed);
    round(&stage, &program, vec![run]);
    next_try_hears(&stage, &program, expected);
}

/// The last page before the one that never came.
#[test]
fn nor_does_a_silent_one() {
    let (stage, program) = before_its_tests();
    let expected = what_may_be_told(&stage, RequestFailed);
    let silent = || on_a_page_of_somebody(&stage, RequestFailed);
    let passes = || shows(&stage, &[]);
    round(&stage, &program, vec![silent(), passes(), passes()]);
    round(&stage, &program, vec![silent()]);
    next_try_hears(&stage, &program, expected);
}

/// The checks of others: only their reason is told.
#[test]
fn nor_does_the_check_of_the_owner() {
    let (stage, program) = before_its_tests();
    let run = on_a_page_of_somebody(&stage, ExpectationFailed);
    round(
        &stage,
        &program,
        vec![shows(&stage, &[]), shows(&stage, MISSING), run],
    );
    assert_eq!(program.goes_on(), Now::NoUpdate);
    let heard = format!("{:?}", stage.builds.orders()[1].last_failure);
    assert!(heard.contains("ExpectationFailed"), "{heard}");
    assert!(!heard.contains("Ana"), "{heard}");
}

/// The comparison promises to have no text in it. If it breaks that with a whole failure, nothing gets out.
#[test]
fn nor_does_the_comparison() {
    let (stage, program) = before_its_tests();
    let expected = what_may_be_told(&stage, ExpectationFailed);
    let mut run = on_a_page_of_somebody(&stage, ExpectationFailed);
    let StepRun::Failed(failure) = run.steps.remove(1) else {
        panic!("{run:?}");
    };
    let says = Compared {
        verdict: Verdict::Failed,
        failure: Some(LastFailure::CheckFailed(failure)),
        differs: None,
        not_seen: Default::default(),
    };
    stage.four_way.says.next((), says);
    round(&stage, &program, vec![]);
    assert_eq!(stage.four_way.says.left(), 0);
    next_try_hears(&stage, &program, expected);
}

const NOT_IN_THE_LIST: &str = "/a-page-that-is-not-in-the-owners-list";

/// A version chooses where its links and redirects lead, so it could write a word of a page there.
const CHOSEN_BY_A_VERSION: [&str; 6] = [
    "/a/Ana",
    "/Ana?about=1",
    "/messages/Ana",
    "/messages/?about=Ana",
    "/Messages",
    "/mess%61ges",
];

#[test]
fn a_page_that_the_owner_did_not_write_down_has_no_name() {
    for path in CHOSEN_BY_A_VERSION {
        let (stage, program) = before_its_tests();
        let mut expected = what_may_be_told(&stage, ExpectationFailed);
        expected.observed.path = NOT_IN_THE_LIST.to_owned().try_into().unwrap();
        let run = on(&stage, path, ExpectationFailed);
        round(&stage, &program, vec![run]);
        next_try_hears(&stage, &program, expected);
    }
}

/// The step says which silence it is. Otherwise a version could be silent on another page each time, and
/// nobody would ever hold it against it.
#[test]
fn a_silent_step_is_the_same_one_on_every_page() {
    let (stage, program) = before_its_tests();
    let mut expected = what_may_be_told(&stage, RequestFailed);
    expected.observed.path = NOT_IN_THE_LIST.to_owned().try_into().unwrap();
    let passes = || shows(&stage, &[]);
    let first = on(&stage, "/messages", RequestFailed);
    round(&stage, &program, vec![first, passes(), passes()]);
    let second = on(&stage, "/a/Ana", RequestFailed);
    round(&stage, &program, vec![second]);
    next_try_hears(&stage, &program, expected);
}
