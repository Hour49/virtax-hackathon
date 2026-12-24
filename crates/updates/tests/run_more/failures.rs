//! What fails outside of the versions, and what the owner hears about it.

use crate::stage::{
    BROKEN, GOOD, HANGS_UP, How, NEW, Now, Program, Stage, Wish, a_wish, id, no_answer, not_typed,
};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::LiveStore;
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};
use yours_core::ports::versions::{CheckError, CheckRun, StepRun};
use yours_core::serves::World;
use yours_core::version::OldVersionSafety::Safe;
use yours_core::version::{Part, UpdateState, Verdict};
use yours_testkit::build::release;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;

const STEPS: Wish = a_wish("steps", &["pupil-1"], &[GOOD], None);

fn until(stage: &Stage, program: &Program, state: UpdateState) {
    while stage.record().state != state {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
}

/// Everything about the new version of `steps` has passed except the comparison, so the next round makes
/// the worlds of the comparison first.
fn only_the_comparison_is_left() -> (Stage, Program) {
    let stage = Stage::new(&[STEPS]);
    let program = stage.program();
    stage.begins(&program);
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage.four_way.faults.next((), no_answer());
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    let found = stage.candidate("steps").unwrap().found;
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.contains_key(&Part::Comparison));
    (stage, program)
}

/// The main app is ours. If it can't start, no version is to blame, and none loses a round.
#[test]
fn a_main_app_that_cannot_start_costs_no_round() {
    for fault in [FleetFault::CannotStart, FleetFault::StillStarting] {
        let (stage, program) = only_the_comparison_is_left();
        for _ in 0..5 {
            stage.fleet.faults.next(FleetCall::CopyWorld, fault);
            program.why_not_now();
        }
        assert_eq!(stage.rounds("steps"), 1);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new");
    }
}

/// Three of the five worlds are there when the data of the fourth can't be changed. They go at once, and
/// not only when somebody calls again.
#[test]
fn worlds_that_were_made_go_when_the_next_one_fails() {
    let (stage, program) = only_the_comparison_is_left();
    stage.live.faults.next(LiveCall::Migrate, LiveFault::Fails);
    program.why_not_now();
    assert_eq!(stage.live.faults.left(), 0);
    assert_eq!(stage.worlds(), 0);
}

/// The comparison takes five machines, so it does not run again for nothing.
#[test]
fn a_comparison_that_has_passed_is_not_repeated() {
    let stage = Stage::new(&[STEPS]);
    let program = stage.program();
    stage.begins(&program);
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage.checks.faults.next((), no_answer());
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.times_asked("comparison of steps with main"), 1);
}

/// The check itself is bad. It says nothing about the version, and it has the same limit.
#[test]
fn a_check_that_cannot_be_used_costs_a_round_and_no_try() {
    let stage = Stage::new(&[STEPS]);
    let program = stage.program();
    stage.begins(&program);
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    let why = "it has no place for this".to_owned();
    stage.checks.faults.next((), CheckError::BadCheck { why });
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    assert_eq!(stage.rounds("steps"), 1);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.builds.orders().len(), 1);
}

/// The first step has passed, and nobody knows what the others would have shown. That is no pass, for the
/// new app and for a version.
#[test]
fn a_check_that_was_cut_off_has_not_passed() {
    for steps in [0, 1] {
        let cut_off = || CheckRun {
            steps: vec![StepRun::Passed; steps],
        };
        let stage = Stage::new(&[STEPS]);
        let program = stage.program();
        stage.begins(&program);
        until(&stage, &program, UpdateState::Copied);
        stage.checks.shows.next((), cut_off());
        program.why_not_now();
        assert_eq!(stage.record().state, UpdateState::Copied);
        while stage.record().versions.is_empty() || stage.candidate("steps").is_none() {
            assert_eq!(run(program.updates.go_on()), Now::GoOn);
        }
        stage.checks.shows.next((), cut_off());
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
        let found = stage.candidate("steps").unwrap().found;
        assert_eq!(found[&Part::OwnCheck], Verdict::Unsure);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert_eq!(stage.uses("pupil-1"), "steps, new");
    }
}

/// The same page would answer the same, so nobody asks three times.
#[test]
fn an_old_version_that_cannot_be_typed_into_is_unsafe_at_once() {
    let steps = a_wish("steps", &["pupil-1"], &[BROKEN; 3], None);
    let stage = Stage::new(&[steps]);
    stage.old_with_new.answers(&id("steps"), Err(not_typed()));
    let program = stage.updates();
    let calls = program.places.calls().into_iter();
    assert_eq!(calls.filter(|call| call == "test").count(), 1);
    assert_eq!(stage.uses("pupil-1"), "main");
}

/// Somebody took the release away, or its files are damaged. Waiting would not help.
#[test]
fn a_release_that_is_not_there_any_more_stops_the_update() {
    let why = "a planned failure".to_owned();
    for error in [ReleaseError::Missing, ReleaseError::Damaged { why }] {
        let stage = Stage::new(&[STEPS]);
        let program = stage.program();
        stage.begins(&program);
        until(&stage, &program, UpdateState::Copied);
        stage.releases.faults.next((), error.clone());
        let why = error.to_string();
        assert_eq!(program.ends(), How::Stopped { why });
        assert!(!stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, old");
    }
}

/// Its app is another one than when the update began.
#[test]
fn a_release_that_changed_meanwhile_stops_the_update() {
    let stage = Stage::new(&[STEPS]);
    *stage.new_app.lock().unwrap() = HANGS_UP;
    let program = stage.program();
    stage.begins(&program);
    program.why_not_now();
    let changed = NewRelease {
        app: run(stage.releases.release(&release("release-1")))
            .unwrap()
            .app,
        ..run(stage.releases.release(&release(NEW))).unwrap()
    };
    stage.releases.add(changed);
    assert!(matches!(program.ends(), How::Stopped { .. }));
    assert!(!stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// Both can be over in a minute, so the update waits and says why.
#[test]
fn a_new_app_that_nobody_could_look_at_is_no_verdict() {
    let ways: [fn(&Stage); 2] = [
        |stage| {
            let why = "a planned failure".to_owned();
            stage.releases.faults.next((), ReleaseError::Failed { why });
        },
        |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::StillStarting);
        },
    ];
    for fails in ways {
        let stage = Stage::new(&[STEPS]);
        let program = stage.program();
        stage.begins(&program);
        until(&stage, &program, UpdateState::Copied);
        fails(&stage);
        assert!(!program.why_not_now().is_empty());
        assert_eq!(stage.record().state, UpdateState::Copied);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new");
    }
}

/// That says nothing about the new app. The owner hears it, and can stop the update.
#[test]
fn an_owners_check_about_somebody_unknown_is_no_verdict() {
    let stage = Stage::new(&[STEPS]);
    let mut new = run(stage.releases.release(&release(NEW))).unwrap();
    let mut check = serde_json::to_value(&new.owner_checks[0]).unwrap();
    check["scenes"][0]["as"] = "nobody-we-know".into();
    new.owner_checks = vec![serde_json::from_value(check).unwrap()];
    stage.releases.add(new);
    let program = stage.program();
    stage.begins(&program);
    for _ in 0..3 {
        assert!(program.why_not_now().contains("not in the copy"));
    }
    assert_eq!(run(program.updates.stop("a wrong check")), Ok(()));
    assert!(matches!(program.ends(), How::Stopped { .. }));
    assert!(!stage.check(&program));
}

#[test]
fn the_first_reason_to_stop_stays() {
    let stage = Stage::new(&[STEPS]);
    let program = stage.program();
    stage.begins(&program);
    assert_eq!(run(program.updates.stop("the first one")), Ok(()));
    assert_eq!(run(program.updates.stop("the second one")), Ok(()));
    let why = "the first one".to_owned();
    assert_eq!(program.ends(), How::Stopped { why });
}

/// The program ended after the switcher had stopped the update, and before anybody wrote down why.
#[test]
fn an_update_that_was_stopped_always_says_something() {
    let stage = Stage::new(&[STEPS]);
    let program = stage.program();
    stage.begins(&program);
    until(&stage, &program, UpdateState::Ready);
    let mut record = stage.record();
    record.state = UpdateState::Stopped;
    run(stage.ledger.save_update(&record)).unwrap();
    let How::Stopped { why } = program.ends() else {
        panic!("it was switched");
    };
    assert!(!why.is_empty());
    assert_eq!(stage.record().why_stopped, Some(why));
}

/// The program ends in the middle of the switch, before the new release is live.
fn a_switch_that_is_cut_off() -> Stage {
    let stage = Stage::new(&[STEPS]);
    let program = stage.start(Places::hanging_at("hold pages", Hangs::After));
    run(program.updates.recover()).unwrap();
    stage.begins(&program);
    program.goes_as_far_as_it_can();
    assert_eq!(run(stage.ledger.open_operations()).unwrap().len(), 1);
    stage
}

#[test]
fn a_switch_that_was_cut_off_says_so() {
    let stage = a_switch_that_is_cut_off();
    let program = stage.repair();
    assert!(!stage.check(&program));
    let why = stage.record().why_stopped.unwrap();
    assert!(why.contains("cut off"), "{why}");
}

/// The ledger does not answer about the copy. The switch is ended all the same, because it keeps
/// everybody out.
#[test]
fn a_switch_is_ended_also_when_the_copy_is_not() {
    let stage = a_switch_that_is_cut_off();
    let faults = &stage.ledger.faults;
    faults.next(LedgerCall::ReadOperation, LedgerFault::Fails);
    let program = stage.start(Places::default());
    assert!(run(program.updates.recover()).is_err());
    assert_eq!(stage.ledger.faults.left(), 0);
    assert_eq!(run(stage.ledger.open_operations()), Ok(vec![]));
    let access = run(stage.live.everyone(&World::Live)).unwrap();
    assert!(!access.is_empty());
    let program = stage.repair();
    assert!(!stage.check(&program));
}

/// The first person has lost something, so the try has failed already.
#[test]
fn nobody_looks_for_more_records_after_some_are_lost() {
    let people = &["pupil-1", "pupil-2"];
    let steps = a_wish("steps", people, &[crate::stage::LOSES], Some(Safe));
    let stage = Stage::new(&[steps]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().versions.is_empty() || stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    let asked = stage.asked().into_iter();
    let records = asked.filter(|asked| asked.starts_with("records of"));
    assert_eq!(records.count(), 1);
}
