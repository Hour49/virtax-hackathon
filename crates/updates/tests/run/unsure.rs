//! "We don't know": it never counts as passed, costs no try, and has a limit.

use crate::outside::until_it_ends;
use crate::stage::{
    BROKEN, GOOD, HANGS_UP, How, NOT_COMPARED, Now, Program, SILENT, Stage, TOO_LARGE, Wish,
    a_wish, id, no_answer, no_page, not_typed, our_failure,
};
use std::sync::atomic::Ordering;
use yours_core::formats::check::FailureReason::{PageTooLarge, RequestFailed};
use yours_core::ports::versions::{LastFailure, TEXT_FIELD, VisitError};
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_updates::plan::MOST_ROUNDS;

const fn steps(
    tries: &'static [&'static str],
    old: Option<yours_core::version::OldVersionSafety>,
) -> Wish {
    a_wish("steps", &["pupil-1"], tries, old)
}

/// We don't know why, on purpose and every time.
#[test]
fn a_version_that_never_answers_does_not_stop_the_update() {
    for (old, to) in [
        (Some(Safe), "steps, old"),
        (Some(Unsafe), "main"),
        (None, "main"),
    ] {
        let good = a_wish("good", &["pupil-2"], &[GOOD], None);
        let stage = Stage::new(&[steps(&[NOT_COMPARED], old), good]);
        let program = stage.updates();
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), to);
        assert_eq!(stage.uses("pupil-2"), "good, new");
        let asked = stage.times_asked("comparison of steps with main");
        assert_eq!(asked, usize::from(MOST_ROUNDS));
        let orders = stage.builds.orders().into_iter();
        let its = orders.filter(|order| order.old.id == id("steps"));
        assert_eq!(its.count(), 1, "it costs no try");
    }
}

/// Only the version gives no answer, and in a second round, in new worlds, it is the same. So the next
/// try hears of it, and a version that can be repaired is not left behind.
#[test]
fn a_version_that_stays_silent_gets_another_try() {
    for (text, asked, reason) in [
        (HANGS_UP, "check of steps on steps", Some(RequestFailed)),
        (TOO_LARGE, "check of steps on steps", Some(PageTooLarge)),
        (SILENT, "comparison of steps with main", None),
    ] {
        let tries: &'static [&'static str] = vec![text, GOOD].leak();
        let stage = Stage::new(&[steps(tries, None)]);
        stage.begins(&stage.program());
        for _ in 0..200 {
            // Each piece of work in a program of its own: what the first round said is in the ledger.
            if run(stage.program().updates.go_on()) == Now::NoUpdate {
                break;
            }
        }
        assert!(stage.check(&stage.program()));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "it {text}");
        assert_eq!(
            stage.times_asked(asked),
            3,
            "two silent rounds and a good one"
        );
        let orders = stage.builds.orders();
        assert_eq!(orders.len(), 2);
        match &orders[1].last_failure {
            Some(LastFailure::CheckFailed(failure)) if reason.is_some() => {
                assert_eq!(Some(failure.reason), reason);
            }
            other => assert_eq!(*other, Some(no_page()), "it {text}"),
        }
    }
}

/// It can do that in each try, and then the tries are over.
#[test]
fn a_version_that_is_silent_in_every_try_stays_behind() {
    let stage = Stage::new(&[steps(&[HANGS_UP; 3], Some(Safe))]);
    let program = stage.updates();
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert_eq!(stage.builds.orders().len(), 3);
    // The AI wrote the same code each time, so it is one build, and it has three rounds in all.
    let asked = stage.times_asked("check of steps on steps");
    assert_eq!(asked, usize::from(MOST_ROUNDS));
}

/// What was found once is not asked again, also when another part said nothing.
#[test]
fn only_what_is_unknown_is_tested_again() {
    let stage = Stage::new(&[steps(&[NOT_COMPARED], Some(Safe))]);
    stage.updates();
    assert_eq!(stage.times_asked("check of steps on steps"), 1);
    assert_eq!(stage.times_asked("the owner's check on steps"), 1);
    assert_eq!(stage.times_asked("records of pupil-1 in steps"), 1);
}

/// The answer that comes in the end counts.
#[test]
fn a_test_that_is_cut_off_once_passes_the_next_time() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let hung_up = yours_core::ports::guest::DialError::NoAnswer { why: "once".into() };
    let hung_up = yours_core::ports::versions::VisitError::Dial(hung_up);
    stage.four_way.faults.next((), hung_up.into());
    let program = stage.updates();
    assert_eq!(stage.four_way.faults.left(), 0);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

fn until_a_candidate(stage: &Stage, program: &Program) {
    while stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
}

/// Our database fails. The call ends, so the program does not spin, and it says why.
#[test]
fn our_own_failure_ends_the_call_and_is_no_verdict() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    stage.checks.faults.next((), our_failure());
    let now = run(program.updates.go_on());
    assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
    let found = stage.candidate("steps").unwrap().found;
    assert_eq!(found, [].into(), "nothing was found out");
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    assert_eq!(stage.builds.orders().len(), 1);
}

/// A failure of ours, made on purpose.
type Fails = fn(&Stage);

/// A version could cause the first four itself, and the others are ours for certain.
const OURS: [(&str, Fails); 11] = [
    ("check", |stage| {
        stage.checks.faults.next((), our_failure());
        stage.checks.faults.next((), our_failure());
    }),
    ("comparison", |stage| {
        stage.four_way.faults.next((), our_failure());
        stage.trouble.main_app.store(true, Ordering::SeqCst);
    }),
    ("records", |stage| {
        stage.trouble.records.store(1, Ordering::SeqCst);
        stage.trouble.main_app.store(true, Ordering::SeqCst);
    }),
    ("no world", |stage| {
        let faults = &stage.fleet.faults;
        faults.next(FleetCall::CopyWorld, FleetFault::Lost);
        faults.next(FleetCall::CopyWorld, FleetFault::Lost);
    }),
    ("no room", |stage| {
        let faults = &stage.fleet.faults;
        faults.next(FleetCall::CopyWorld, FleetFault::Full);
    }),
    // It worked on the copy for the plain new app, so it is not the fault of the version.
    ("database change", |stage| {
        stage
            .live
            .faults
            .next(LiveCall::Migrate, LiveFault::Refuses);
    }),
    ("database change, not reached", |stage| {
        stage.live.faults.next(LiveCall::Migrate, LiveFault::Fails);
    }),
    ("release", |stage| {
        stage.live.faults.next(LiveCall::Switch, LiveFault::Lost);
    }),
    ("gate", |stage| {
        stage.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    }),
    ("begin", |stage| {
        let faults = &stage.ledger.faults;
        faults.next(LedgerCall::Save, LedgerFault::Fails);
    }),
    // The round is in the ledger, and nobody said so.
    ("begin, stored", |stage| {
        let faults = &stage.ledger.faults;
        faults.next(LedgerCall::Save, LedgerFault::FailsButDone);
    }),
];

/// Everything of ours that a round of tests needs, and more often than there are rounds. A database that
/// is away for some minutes must not cost anybody their version.
///
/// A version could cause the first four itself. There the trouble lasts until we look at the plain new app.
/// The others are ours for certain, and nobody has to look.
#[test]
fn our_own_failures_cost_nobody_their_version() {
    for (number, (name, fails)) in OURS.into_iter().enumerate() {
        let stage = Stage::new(&[steps(&[GOOD], None)]);
        let program = stage.program();
        stage.begins(&program);
        until_a_candidate(&stage, &program);
        for _ in 0..2 * MOST_ROUNDS {
            fails(&stage);
            let now = run(program.updates.go_on());
            assert!(matches!(now, Now::NotNow { .. }), "{name}: {now:?}");
            assert_eq!(stage.rounds("steps"), 0, "{name}: it is given back");
            assert_eq!(stage.fleet.faults.left(), 0, "{name}");
            assert_eq!(stage.checks.faults.left(), 0, "{name}");
        }
        let looks = if number < 4 { 2 * MOST_ROUNDS } else { 0 };
        assert_eq!(program.looks(), usize::from(looks), "{name}");
        stage.trouble.main_app.store(false, Ordering::SeqCst);
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{name}");
        assert_eq!(stage.builds.orders().len(), 1, "{name}: it costs no try");
        // What was found out before the failure is not asked again.
        let own_checks = stage.times_asked("check of steps on steps");
        assert_eq!(own_checks, 1, "{name}");
    }
}

/// Only the rounds that the version itself wasted count, whatever happens between them.
#[test]
fn a_failure_of_ours_gives_a_silent_version_no_more_rounds() {
    let stage = Stage::new(&[steps(&[GOOD], Some(Safe))]);
    for _ in 0..MOST_ROUNDS {
        stage.four_way.faults.next((), our_failure());
        stage.four_way.faults.next((), no_answer());
    }
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    stage.trouble.main_app.store(true, Ordering::SeqCst);
    for wasted in 0..MOST_ROUNDS {
        program.why_not_now();
        assert_eq!(stage.rounds("steps"), wasted);
    }
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert_eq!(stage.four_way.faults.left(), 0);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// A version that does this could do it each time, and hold up the update for ever.
#[test]
fn what_a_version_can_cause_uses_up_the_round() {
    let ways: [(&str, Fails); 5] = [
        ("no answer", |stage| {
            stage.checks.faults.next((), no_answer());
        }),
        // It switched its own machine off.
        ("gone", |stage| {
            let gone = VisitError::NotATest;
            stage.checks.faults.next((), gone.into());
        }),
        ("gone in the comparison", |stage| {
            let gone = VisitError::NotATest;
            stage.four_way.faults.next((), gone.into());
        }),
        ("does not start", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::CannotStart);
        }),
        ("starts for ever", |stage| {
            let faults = &stage.fleet.faults;
            faults.next(FleetCall::CopyWorld, FleetFault::StillStarting);
        }),
    ];
    for (name, wastes) in ways {
        let stage = Stage::new(&[steps(&[GOOD], None)]);
        let program = stage.program();
        stage.begins(&program);
        until_a_candidate(&stage, &program);
        wastes(&stage);
        assert_eq!(run(program.updates.go_on()), Now::GoOn, "{name}");
        assert_eq!(stage.rounds("steps"), 1, "{name}");
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{name}");
    }
}

/// The AI made the field a list, and the check has to type into it. That is the fault of the code, and not
/// of the check, so the next try hears what a field has to be. It gets nothing that the check runner says:
/// that tells what the check does.
#[test]
fn a_field_that_cannot_be_typed_into_costs_a_try() {
    let ways: [(&str, Fails); 2] = [
        ("check", |stage| stage.checks.faults.next((), not_typed())),
        ("comparison", |stage| {
            stage.four_way.faults.next((), not_typed());
        }),
    ];
    for (name, fails) in ways {
        let stage = Stage::new(&[steps(&[GOOD, GOOD], None)]);
        let program = stage.program();
        stage.begins(&program);
        until_a_candidate(&stage, &program);
        fails(&stage);
        assert_eq!(program.goes_on(), Now::NoUpdate, "{name}");
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{name}");
        let orders = stage.builds.orders();
        assert_eq!(orders.len(), 2, "{name}");
        let why = TEXT_FIELD.to_owned();
        let expected = Some(LastFailure::OtherTest { why });
        assert_eq!(orders[1].last_failure, expected, "{name}");
    }
}

/// The ledger is away too, so nobody can write down that the round is given back.
#[test]
fn a_round_that_cannot_be_given_back_stays_used() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    let trouble = &stage.trouble.ledger_goes_away;
    trouble.store(true, Ordering::SeqCst);
    program.why_not_now();
    stage.ledger_is_back();
    assert_eq!(stage.rounds("steps"), 1);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// Waiting has no limit of its own, so somebody must be able to end it.
#[test]
fn the_owner_can_stop_an_update_that_waits_for_us() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    stage.trouble.main_app.store(true, Ordering::SeqCst);
    for _ in 0..20 {
        stage.four_way.faults.next((), our_failure());
        program.why_not_now();
    }
    assert_eq!(run(program.updates.stop("another day")), Ok(()));
    let why = "another day".to_owned();
    assert_eq!(program.ends(), How::Stopped { why });
    assert!(!stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// The test of the old version waits for us in the same way, and its answer counts in the end.
#[test]
fn our_own_failures_do_not_make_an_old_version_unsafe() {
    let stage = Stage::new(&[steps(&[BROKEN; 3], None)]);
    stage.old_with_new.answers(&id("steps"), Err(our_failure()));
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    stage.trouble.main_app.store(true, Ordering::SeqCst);
    for _ in 0..2 * MOST_ROUNDS {
        program.why_not_now();
    }
    stage.trouble.main_app.store(false, Ordering::SeqCst);
    stage.old_with_new.says(&id("steps"), Some(Safe));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// After the last round nobody may use it.
#[test]
fn an_old_version_that_stays_unknown_counts_as_unsafe() {
    let stage = Stage::new(&[steps(&[BROKEN; 3], None)]);
    stage.old_with_new.answers(&id("steps"), Err(no_answer()));
    let program = stage.updates();
    let calls = program.places.calls().into_iter();
    let tests = calls.filter(|call| call == "test").count();
    assert_eq!(tests, usize::from(MOST_ROUNDS));
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "main");
    assert!(stage.version("steps").cannot_start);
}

/// If the program ended each time that a version is tested, a counter in memory would begin again.
#[test]
fn a_restart_gives_no_round_away() {
    let stage = Stage::new(&[steps(&[HANGS_UP], Some(Safe))]);
    let program = stage.program();
    stage.begins(&program);
    until_a_candidate(&stage, &program);
    for round in 1..=MOST_ROUNDS {
        let program = stage.start(Places::hanging_at("run", Hangs::Before));
        run(program.updates.recover()).unwrap();
        assert_eq!(
            until_it_ends(program.updates.go_on()),
            None,
            "round {round}"
        );
    }
    assert_eq!(stage.times_asked("check of steps on steps"), 0);
    let program = stage.repair();
    assert_eq!(stage.times_asked("check of steps on steps"), 0);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// The plain new app is ours, and nobody can be hostile in it. So this has no limit, and nobody is
/// touched meanwhile.
#[test]
fn an_unsure_new_app_goes_no_further() {
    let stage = Stage::new(&[steps(&[GOOD], None)]);
    *stage.new_app.lock().unwrap() = HANGS_UP;
    let program = stage.program();
    stage.begins(&program);
    for _ in 0..5 {
        program.why_not_now();
    }
    assert_eq!(stage.builds.orders().len(), 0);
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    *stage.new_app.lock().unwrap() = GOOD;
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}
