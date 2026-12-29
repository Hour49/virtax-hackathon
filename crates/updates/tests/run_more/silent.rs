//! Which silence is the same one, and what counts more than silence.

use crate::outside::until_it_ends;
use crate::stage::{GOOD, Now, Program, Stage, Wish, a_wish};
use yours_core::formats::check::FailureReason::{self, ExpectationFailed, RequestFailed};
use yours_core::ids::VersionId;
use yours_core::machine::MachineState;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::LiveStore;
use yours_core::ports::updates::Releases;
use yours_core::ports::versions::{CheckRun, LastFailure, StepRun, VisitError};
use yours_core::serves::{AppVersion, World};
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::{Part, Verdict};
use yours_testkit::answers::check_run;
use yours_testkit::build::release;
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;

/// Until the first round of tests of the new version. The owner has two checks.
pub fn before_its_tests() -> (Stage, Program) {
    before_the_tests_of_the_last(&[a_wish("steps", &["pupil-1"], &[GOOD, GOOD], Some(Safe))])
}

/// The last one is `steps`.
fn before_the_tests_of_the_last(wishes: &[Wish]) -> (Stage, Program) {
    let stage = Stage::new(wishes);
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
pub fn shows(stage: &Stage, fails: &[(u64, FailureReason)]) -> CheckRun {
    let check = stage.version("steps").build.unwrap().check;
    let fails: Vec<_> = fails.iter().map(|(step, why)| (1, *step, *why)).collect();
    check_run(check.to_run(), &fails).unwrap()
}

/// One round. The runs are, in this order, that of its own check, the same without the wish if it passed, and
/// those of the owner's two.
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
/// Its own check without the wish, as it should be.
pub const MISSING: &[(u64, FailureReason)] = &[(2, ExpectationFailed)];
const SILENT: &[(u64, FailureReason)] = &[(2, RequestFailed)];

/// The first check of the owner is not the second one, although it is the same step.
#[test]
fn silence_in_another_check_is_another_one() {
    let (stage, program) = before_its_tests();
    round(&stage, &program, &[PASSES, MISSING, SILENT, PASSES]);
    round(&stage, &program, &[PASSES, SILENT]);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Unsure);
}

/// The same for the checks of two parents, although each one is asked in a world of its own.
#[test]
fn silence_in_the_check_of_another_parent_is_another_one() {
    let on = |id, parent, people| Wish {
        parent,
        ..a_wish(id, people, &[GOOD, GOOD], Some(Safe))
    };
    let (stage, program) = before_the_tests_of_the_last(&[
        on("first", "main", &["pupil-2"]),
        on("second", "first", &["pupil-3"]),
        on("steps", "second", &["pupil-1"]),
    ]);
    round(
        &stage,
        &program,
        &[PASSES, MISSING, SILENT, PASSES, PASSES, PASSES],
    );
    round(&stage, &program, &[PASSES, SILENT]);
    assert_eq!(found(&stage, Part::ParentChecks), Verdict::Unsure);
    round(&stage, &program, &[PASSES, SILENT]);
    assert_eq!(found(&stage, Part::ParentChecks), Verdict::Failed);
}

/// Both are silent, and later only the first one is. The first place counts each time, and the next try
/// hears which one it was.
#[test]
fn the_first_silence_of_a_part_counts() {
    let (stage, program) = before_its_tests();
    round(
        &stage,
        &program,
        &[PASSES, MISSING, SILENT, &[(1, RequestFailed)]],
    );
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
    round(&stage, &program, &[PASSES, MISSING, SILENT, fails]);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Failed);
}

fn run_once(program: &Program) -> Now {
    run(program.updates.go_on())
}

/// A check that was cut off says nothing. It hides no silence of another one, before it or after it.
#[test]
fn silence_counts_more_than_a_check_that_says_nothing() {
    for is_silent_first in [true, false] {
        let (stage, program) = before_its_tests();
        for number in 1..=2 {
            if number == 1 {
                stage.checks.shows.next((), shows(&stage, PASSES));
                stage.checks.shows.next((), shows(&stage, MISSING));
            }
            let cut_off = CheckRun { steps: vec![] };
            let mut owners = [shows(&stage, SILENT), cut_off];
            if !is_silent_first {
                owners.reverse();
            }
            for run in owners {
                stage.checks.shows.next((), run);
            }
            assert_eq!(run_once(&program), Now::GoOn);
        }
        assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Failed);
    }
}

/// The owner's second check passes. That says nothing about the first one.
#[test]
fn a_check_that_passes_does_not_answer_for_another_one() {
    let (stage, program) = before_its_tests();
    stage.checks.shows.next((), shows(&stage, PASSES));
    stage.checks.shows.next((), shows(&stage, MISSING));
    stage.checks.shows.next((), CheckRun { steps: vec![] });
    assert_eq!(run_once(&program), Now::GoOn);
    assert_eq!(stage.times_asked("the owner's check on steps"), 1);
    assert_eq!(found(&stage, Part::OwnerChecks), Verdict::Unsure);
}

/// As in a check with two scenes: each has a step without an answer, and later only the first one.
#[test]
fn the_first_silent_step_of_a_check_counts() {
    let (stage, program) = before_its_tests();
    let mut both = shows(&stage, &[(1, RequestFailed)]);
    both.steps[1] = shows(&stage, SILENT).steps[1].clone();
    stage.checks.shows.next((), both);
    assert_eq!(run_once(&program), Now::GoOn);
    round(&stage, &program, &[&[(1, RequestFailed)]]);
    assert_eq!(found(&stage, Part::OwnCheck), Verdict::Failed);
}

/// Goes on until the program ends at this call. The worlds that are there then, and the new version.
fn worlds_at(stage: &Stage, call: &'static str) -> (Vec<World>, VersionId) {
    let program = stage.program();
    stage.begins(&program);
    while stage.record().versions.is_empty() || stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    let program = stage.start(Places::hanging_at(call, Hangs::Before));
    run(program.updates.recover()).unwrap();
    assert_eq!(until_it_ends(program.updates.go_on()), None);
    let machines = run(stage.ledger.machines()).unwrap().into_iter();
    let there = machines.filter(|row| row.state != MachineState::Gone && row.world != World::Live);
    let mut worlds: Vec<_> = there.map(|row| row.world).collect();
    worlds.sort();
    worlds.dedup();
    (worlds, stage.candidate("steps").unwrap().version)
}

/// In the invented school everybody uses the main app, and only the test people of the check are moved to the
/// version. The first world is for its own check. Nobody of the live school has a wish there.
#[test]
fn only_the_test_people_get_the_new_version_in_a_test_world() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let (worlds, new) = worlds_at(&stage, "run");
    let [world] = &worlds[..] else {
        panic!("{worlds:?}");
    };
    let mut moved = Vec::new();
    for (who, access) in run(stage.live.everyone(world)).unwrap() {
        if *access.version() != AppVersion::Main {
            assert_eq!(*access.version(), AppVersion::Wish(new.clone()));
            moved.push(who.to_string());
        }
    }
    assert_eq!(moved, ["pupil-6"]);
}

/// A copy of the live data says about everybody else what the live system says. The author of the wish uses the
/// version there, too.
#[test]
fn nobody_else_is_moved_in_a_copy_of_the_live_data() {
    let wishes = [
        a_wish("steps", &["pupil-1"], &[GOOD], None),
        a_wish("good", &["pupil-2"], &[GOOD], None),
    ];
    let stage = Stage::new(&wishes);
    let (worlds, _) = worlds_at(&stage, "compare");
    assert_eq!(worlds.len(), 5);
    let live = run(stage.live.everyone(&World::Live)).unwrap();
    for world in &worlds {
        let there = run(stage.live.everyone(world)).unwrap();
        assert_eq!(live.len(), there.len());
        for ((who, before), (_, after)) in live.iter().zip(&there) {
            if !["pupil-1", "pupil-6"].contains(&who.as_str()) {
                assert_eq!(after.version(), before.version(), "{who}");
            }
        }
    }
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

/// A step that found the wrong thing on a page with this status.
fn on_an_error_page(stage: &Stage, step: u64, status: u16) -> CheckRun {
    let mut run = shows(stage, &[(step, ExpectationFailed)]);
    for step in &mut run.steps {
        if let StepRun::Failed(failure) = step {
            failure.observed.status = Some(u64::from(status).try_into().unwrap());
        }
    }
    run
}

/// The app says 502 when our doorman gave up, and also when its code breaks. Nobody can tell the two apart.
#[test]
fn an_error_page_is_a_silence_until_it_comes_again() {
    for status in [502, 503, 504] {
        let (stage, program) = before_its_tests();
        let next = |step| {
            let run = on_an_error_page(&stage, step, status);
            stage.checks.shows.next((), run);
            assert_eq!(run_once(&program), Now::GoOn);
        };
        next(1);
        assert_eq!(found(&stage, Part::OwnCheck), Verdict::Unsure, "{status}");
        // In another place, it is another one.
        next(2);
        assert_eq!(found(&stage, Part::OwnCheck), Verdict::Unsure, "{status}");
        next(2);
        assert_eq!(found(&stage, Part::OwnCheck), Verdict::Failed, "{status}");
        assert_eq!(program.goes_on(), Now::NoUpdate);
        // The next try has to hear what the page was.
        let Some(LastFailure::CheckFailed(failure)) = &stage.builds.orders()[1].last_failure else {
            panic!("the next try hears of the check");
        };
        assert_eq!(failure.reason, ExpectationFailed);
        assert_eq!(
            failure.observed.status,
            Some(u64::from(status).try_into().unwrap())
        );
    }
}

/// The app says these itself, so once is enough.
#[test]
fn another_error_fails_at_once() {
    for status in [200, 403, 404, 500, 501, 505] {
        let (stage, program) = before_its_tests();
        let run = on_an_error_page(&stage, 2, status);
        stage.checks.shows.next((), run);
        assert_eq!(run_once(&program), Now::GoOn);
        assert_eq!(found(&stage, Part::OwnCheck), Verdict::Failed, "{status}");
    }
}

/// Its own check has to fail without the wish. An error page there says nothing about that.
#[test]
fn an_error_page_without_the_wish_proves_nothing() {
    for (status, says) in [
        (404, Verdict::Passed),
        (500, Verdict::Passed),
        (502, Verdict::Unsure),
        (503, Verdict::Unsure),
        (504, Verdict::Unsure),
    ] {
        let (stage, program) = before_its_tests();
        stage.checks.shows.next((), shows(&stage, PASSES));
        let without = on_an_error_page(&stage, 2, status);
        stage.checks.shows.next((), without);
        assert_eq!(run_once(&program), Now::GoOn);
        assert_eq!(found(&stage, Part::OwnCheck), says, "{status}");
        // The second round asks again, and now there is an answer. No try was lost.
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{status}");
        assert_eq!(stage.builds.orders().len(), 1, "{status}");
    }
}
