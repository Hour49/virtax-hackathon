//! Which silence is the same one, and what counts more than silence.

use crate::stage::{GOOD, Now, Program, Stage, a_wish};
use yours_core::formats::check::FailureReason::{self, ExpectationFailed, RequestFailed};
use yours_core::ports::updates::Releases;
use yours_core::ports::versions::{CheckRun, LastFailure, VisitError};
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::{Part, Verdict};
use yours_testkit::answers::check_run;
use yours_testkit::build::release;
use yours_testkit::run;

/// Until the first round of tests of the new version. The owner has two checks.
fn before_its_tests() -> (Stage, Program) {
    let steps = a_wish("steps", &["pupil-1"], &[GOOD, GOOD], Some(Safe));
    let stage = Stage::new(&[steps]);
    let mut new = run(stage.releases.release(&release(crate::stage::NEW))).unwrap();
    new.owner_checks.push(new.owner_checks[0].clone());
    stage.releases.add(new);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().versions.is_empty() || stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    (stage, program)
}

/// All checks here have two steps.
fn shows(stage: &Stage, fails: &[(u64, FailureReason)]) -> CheckRun {
    let check = stage.version("steps").build.unwrap().check;
    let fails: Vec<_> = fails.iter().map(|(step, why)| (1, *step, *why)).collect();
    check_run(&check, &fails).unwrap()
}

/// One round. The runs are, in this order, those of its own check and of the owner's two.
fn round(stage: &Stage, program: &Program, runs: &[&[(u64, FailureReason)]]) {
    for fails in runs {
        stage.checks.shows.next((), shows(stage, fails));
    }
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    assert_eq!(stage.checks.shows.left(), 0);
}

fn found(stage: &Stage, part: Part) -> Verdict {
    stage.candidate("steps").unwrap().found[&part]
}

const PASSES: &[(u64, FailureReason)] = &[];
const SILENT: &[(u64, FailureReason)] = &[(2, RequestFailed)];

/// The first check of the owner is not the second one, although it is the same step.
#[test]
fn silence_in_another_check_is_another_one() {
    let (stage, program) = before_its_tests();
    round(&stage, &program, &[PASSES, SILENT, PASSES]);
    round(&stage, &program, &[PASSES, SILENT]);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Unsure);
}

/// Both are silent, and later only the first one is. The first place counts each time, and the next try
/// hears which one it was.
#[test]
fn the_first_silence_of_a_part_counts() {
    let (stage, program) = before_its_tests();
    round(&stage, &program, &[PASSES, SILENT, &[(1, RequestFailed)]]);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Unsure);
    let compared = stage.times_asked("comparison of steps with main");
    assert_eq!(compared, 1, "the round goes on after the first silence");
    round(&stage, &program, &[SILENT, PASSES]);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Failed);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let orders = stage.builds.orders();
    let Some(LastFailure::OtherTest { why }) = &orders[1].last_failure else {
        panic!("{:?}", orders[1].last_failure);
    };
    assert!(why.contains("the owner's check"), "{why}");
    assert!(why.contains("check 1, scene 1, step 2"), "{why}");
}

/// Its own check ends in the same place twice, so nothing else is asked in that round.
#[test]
fn a_second_silence_ends_the_round() {
    let (stage, program) = before_its_tests();
    round(&stage, &program, &[SILENT, SILENT, PASSES]);
    assert_eq!(found(&stage, Part::OwnCheck), Verdict::Unsure);
    round(&stage, &program, &[SILENT]);
    assert_eq!(found(&stage, Part::OwnCheck), Verdict::Failed);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Unsure);
}

/// Nothing is unknown about a step that failed, wherever the silent one was.
#[test]
fn a_real_failure_counts_more_than_silence() {
    let silent_first = &[(1, RequestFailed), (2, ExpectationFailed)];
    let run = {
        let (stage, _) = before_its_tests();
        let mut run = shows(&stage, silent_first);
        // As in a check with two scenes, where the second one goes on.
        run.steps[1] = shows(&stage, &[(2, ExpectationFailed)]).steps[1].clone();
        run
    };
    let (stage, program) = before_its_tests();
    stage.checks.shows.next((), run);
    assert_eq!(run_once(&program), Now::GoOn);
    assert_eq!(found(&stage, Part::OwnCheck), Verdict::Failed);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    let Some(LastFailure::CheckFailed(failure)) = &stage.builds.orders()[1].last_failure else {
        panic!("the next try hears of the check");
    };
    assert_eq!(failure.reason, ExpectationFailed);

    let (stage, program) = before_its_tests();
    let fails: &[_] = &[(2, ExpectationFailed)];
    round(&stage, &program, &[PASSES, SILENT, fails]);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Failed);
}

fn run_once(program: &Program) -> Now {
    run(program.updates.go_on())
}

/// A check that can't be used says nothing, and so it hides no silence of another one.
#[test]
fn silence_counts_more_than_a_check_that_says_nothing() {
    let (stage, program) = before_its_tests();
    let cut_off = CheckRun { steps: vec![] };
    for own in [Some(PASSES), None] {
        if let Some(own) = own {
            stage.checks.shows.next((), shows(&stage, own));
        }
        stage.checks.shows.next((), cut_off.clone());
        stage.checks.shows.next((), shows(&stage, SILENT));
        assert_eq!(run_once(&program), Now::GoOn);
    }
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Failed);
}

/// The comparison did not say whose page it was, so it can be a page of the old app.
#[test]
fn a_page_that_nobody_would_see_costs_a_round_if_nobody_knows_whose_it_is() {
    let (stage, program) = before_its_tests();
    let why = "a redirect leaves this view".to_owned();
    let not_shown = VisitError::NotShown { why };
    stage.four_way.faults.next((), not_shown.into());
    assert_eq!(run_once(&program), Now::GoOn);
    assert_eq!(found(&stage, Part::Comparison), Verdict::Unsure);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.builds.orders().len(), 1);
}
