//! What the tests for the acceptance criteria leave open.

use super::outside::{TROUBLE, Trouble};
use super::stage::{Stage, WEEK, ana, calls_of_a_start, plans, play, steps};
use crate::accept::steps::{Asked, Job, KIND, id};
use crate::accept::{Ports, Problem, Stands};
use serde_json::json;
use std::sync::Arc;
use std::task::{Context, Waker};
use yours_core::operation::{
    NoHook, Operation, OperationState, Outcome, Resume, Runner, StepState,
};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{asked, epoch, operation, person, school_time, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;

/// The trial has begun, and the program ended before the ledger knew it.
pub fn cut_off_in_the_trial() -> Stage {
    let calls = calls_of_a_start();
    let begins = calls.iter().position(|name| *name == "change_access");
    let stage = Stage::new();
    let after = begins.unwrap() + 1;
    stage.outside.trouble(after, Trouble::CrashBefore);
    assert_eq!(play(stage.program().start(&ana(), &steps())), None);
    assert!(stage.row(&ana()).stored_trial().is_some());
    stage.outside.forget();
    stage
}

/// Somebody else changes the row, past our rules.
fn changes(stage: &Stage, change: &AccessChange) {
    let now = school_time();
    run(stage.live.change_access(&World::Live, &ana(), change, now)).unwrap();
}

/// No start of ours begins this trial.
fn tries_a_shared_version() -> AccessChange {
    AccessChange::StartTrial {
        version: version("shared"),
        until: school_time().plus(WEEK),
        copies: None,
    }
}

fn says_yes(stage: &Stage) {
    let epoch = stage.row(&ana()).stored_trial().unwrap().epoch;
    changes(stage, &AccessChange::Accept { epoch });
}

/// Somebody takes the start of `steps` back by hand.
fn is_taken_back(stage: &Stage) -> Outcome {
    let log = stage.ledger.clone();
    let runner = Arc::new(Runner::new(log, Arc::new(NoHook)));
    let ports = Ports {
        fleet: stage.fleet.clone(),
        workspace: stage.platform.clone(),
        store: stage.live.clone(),
        release: stage.live.clone(),
        ledger: stage.ledger.clone(),
        clock: stage.clock.clone(),
        runner: runner.clone(),
    };
    let id = id(&steps()).unwrap();
    let operation = run(stage.ledger.operation(&id)).unwrap().unwrap();
    let job = Job::new(Arc::new(ports), Asked::read(&operation).unwrap());
    run(runner.resume(&id, &job.plan(), Resume::Undo)).unwrap()
}

#[test]
fn only_a_checked_wish_can_be_tried() {
    let builds = operation("steps");
    let is_refused = |stage: &Stage, why: &str| {
        let answer = run(stage.program().start(&ana(), &steps()));
        assert_eq!(answer, Err(Problem::NoSuchWish), "{why}");
        assert_eq!(stage.row(&ana()).stored_trial(), None, "{why}");
    };
    // The builder still works on it. A start does not go on with that, because it can take minutes.
    let stage = Stage::new();
    let state = OperationState::Open;
    run(stage.ledger.set_state(&builds, state)).unwrap();
    is_refused(&stage, "it is still being built");
    let wish = run(stage.ledger.operation(&builds)).unwrap().unwrap();
    assert_eq!(wish.state, OperationState::Open);

    let stage = Stage::new();
    for number in 0..wish.steps.len() {
        let said = match number {
            0 => json!({ "no": "no_check" }),
            _ => json!("skipped"),
        };
        let done = StepState::Done(said);
        run(stage.ledger.set_step(&builds, number, &done)).unwrap();
    }
    is_refused(&stage, "it ended with a no");
}

/// Nothing of this start is written down, so nobody goes on with it: Ana has to come again.
#[test]
fn a_start_that_left_no_trace_needs_a_second_click() {
    let stage = Stage::new();
    let fails = LiveFault::Fails;
    stage.live.faults.next(LiveCall::Access, fails);
    let trials = stage.program();
    let told = run(trials.start(&ana(), &steps())).unwrap_err();
    assert!(stage.open().is_empty());
    let text = "We can't do this right now. Please try again in a minute.";
    assert_eq!(told.to_string(), text);
    let again = run(trials.start(&ana(), &steps()));
    assert!(matches!(again, Ok(Stands::Trying(_))), "{again:?}");
}

type GoesWrong = fn(&Stage);

/// Nothing of the wish is in the machine of the parent yet. So trouble with it is about the parent, or
/// about us: virtax called its start off, say, or did not take our key.
#[test]
fn a_parent_that_does_not_start_only_delays_the_wish() {
    let troubles: [(&str, GoesWrong); 3] = [
        ("there is no fork of it", |stage| {
            let fault = PlatformFault::Refused;
            stage.platform.faults.next(PlatformCall::Fork, fault);
        }),
        ("its start is called off", |stage| {
            let fault = PlatformFault::Refused;
            stage.platform.faults.next(PlatformCall::Arrived, fault);
        }),
        ("the app in it does not answer", |stage| {
            let fault = FleetFault::CannotStart;
            stage.fleet.faults.next(FleetCall::Workspace, fault);
        }),
    ];
    for (why, goes_wrong) in troubles {
        let stage = Stage::new();
        goes_wrong(&stage);
        let trials = stage.program();
        let first = run(trials.start(&ana(), &steps()));
        let is_later = matches!(first, Err(Problem::Later { .. }));
        assert!(is_later, "{why}: {first:?}");
        let calls = stage.outside.calls();
        assert!(!calls.contains(&"publish"), "{why}: {calls:?}");
        let second = run(trials.start(&ana(), &steps()));
        let is_trying = matches!(second, Ok(Stands::Trying(_)));
        assert!(is_trying, "{why}: {second:?}");
        stage.is_trying(why);
    }
}

/// From there on, a refusal is about the files. Core says not to repeat it, and a wish that waits for ever
/// would keep its author from trying another one.
#[test]
fn what_the_platform_refuses_ends_the_wish() {
    let calls = calls_of_a_start();
    for refused in ["read_all", "publish"] {
        let number = calls.iter().position(|name| *name == refused).unwrap();
        let stage = Stage::new();
        let platform = stage.platform.clone();
        let refuses = move || {
            let faults = &platform.faults;
            faults.next(PlatformCall::Files, PlatformFault::Refused);
        };
        stage.outside.before(number, refuses);
        let answer = run(stage.program().start(&ana(), &steps()));
        assert!(
            matches!(answer, Err(Problem::Owner { .. })),
            "{refused}: {answer:?}"
        );
        stage.is_ended(WishState::NotBuilt, refused);
    }
}

#[test]
fn a_start_that_is_taken_back_by_hand_leaves_nothing() {
    for (number, name) in calls_of_a_start().iter().enumerate() {
        let stage = Stage::new();
        stage.outside.trouble(number, Trouble::CrashAfter);
        assert_eq!(play(stage.program().start(&ana(), &steps())), None);
        if stage.open().is_empty() {
            continue;
        }
        let why = format!("cut off after call {number}, {name}");
        let outcome = is_taken_back(&stage);
        assert_eq!(outcome, Outcome::Undone { why: None }, "{why}");
        let state = stage.record("steps").state;
        let is_begun = state != WishState::Checking;
        if is_begun {
            stage.is_ended(WishState::NotBuilt, &why);
        }
        let again = run(stage.program().start(&ana(), &steps()));
        assert_eq!(again, Err(Problem::NoSuchWish), "{why}");
    }

    // Whatever else they try by then goes on.
    let stage = cut_off_in_the_trial();
    let epoch = stage.row(&ana()).stored_trial().unwrap().epoch;
    changes(&stage, &AccessChange::EndTrial { epoch });
    changes(&stage, &tries_a_shared_version());
    let row = stage.row(&ana());
    assert_eq!(is_taken_back(&stage), Outcome::Undone { why: None });
    assert_eq!(stage.row(&ana()), row);
}

/// Its commit is still on its way when the program ends, so the row doesn't show it yet.
#[test]
fn a_trial_that_is_late_is_taken_back_too() {
    let calls = calls_of_a_start();
    let begins = calls.iter().position(|name| *name == "change_access");
    let begins = begins.unwrap();
    let stage = Stage::new();
    stage.is_late_at(begins);
    stage.outside.trouble(begins + 1, Trouble::CrashBefore);
    assert_eq!(play(stage.program().start(&ana(), &steps())), None);
    assert_eq!(stage.row(&ana()).stored_trial(), None);
    assert_eq!(is_taken_back(&stage), Outcome::Undone { why: None });
    // If it is still on its way, it lands now.
    run(stage.live.live(&World::Live)).unwrap();
    stage.is_ended(WishState::NotBuilt, "a late trial");
}

/// The trial begins, and its answer is lost. The same call goes out again, and that one is still on its way
/// when its answer is lost too. So the row shows the first trial, and in a moment it has the second one.
#[test]
fn a_trial_that_begins_twice_is_the_last_one() {
    let stage = Stage::new();
    for fault in [LiveFault::LostButDone, LiveFault::Late] {
        stage.live.faults.next(LiveCall::ChangeAccess, fault);
    }
    let trial = || stage.row(&ana()).stored_trial().unwrap().epoch;
    let first = run(stage.program().start(&ana(), &steps()));
    assert!(matches!(first, Err(Problem::Later { .. })), "{first:?}");
    assert_eq!(trial(), epoch(2));

    let trials = stage.program();
    let told = match run(trials.start(&ana(), &steps())) {
        Ok(Stands::Trying(told)) => *told,
        other => panic!("{other:?}"),
    };
    assert_eq!(trial(), epoch(3));
    // They can answer this one.
    assert_eq!(run(trials.trying(&ana())), Ok(Some(told)));
    stage.is_trying("after two lost answers");
}

/// Nobody can say yes before the start is done. If the row says so anyway, that counts.
#[test]
fn a_yes_that_the_row_already_shows_is_kept() {
    let stage = cut_off_in_the_trial();
    says_yes(&stage);
    let row = stage.row(&ana());
    let points = stage.left();
    // Not even by hand.
    let outcome = is_taken_back(&stage);
    assert!(matches!(outcome, Outcome::StillOpen { .. }), "{outcome:?}");
    assert_eq!((stage.row(&ana()), stage.left()), (row, points));

    let stage = cut_off_in_the_trial();
    says_yes(&stage);
    let row = stage.row(&ana());
    let answer = run(stage.program().start(&ana(), &steps()));
    assert_eq!(answer, Ok(Stands::Accepted));
    assert_eq!(stage.row(&ana()), row);
    assert_eq!(stage.opens(&stage.their_fork(), "/"), "my home\n");
}

/// Without the build of this one, nobody could check the other one any more.
#[test]
fn a_version_that_others_are_built_on_keeps_its_build() {
    let stage = cut_off_in_the_trial();
    stage.opens(&stage.their_fork(), "/");
    let build = stage.record("steps").build;
    let other = VersionRecord {
        parent: wish("steps"),
        ..asked("plans")
    };
    run(stage.ledger.save_version(&other)).unwrap();
    stage.move_ana();
    let answer = run(stage.program().start(&ana(), &steps()));
    assert_eq!(answer, Err(Problem::Changed));
    let record = stage.record("steps");
    assert_eq!((record.state, &record.build), (WishState::NotBuilt, &build));
    let point = build.unwrap().clean_point.to_string();
    // Its machines are gone.
    assert_eq!(stage.left(), [point]);
}

/// Until the start is done, nobody can answer. And a trial that no start of ours began is not ours.
#[test]
fn only_a_trial_that_can_be_answered_is_shown() {
    let stage = cut_off_in_the_trial();
    assert_eq!(run(stage.program().trying(&ana())), Ok(None));

    // Somebody has begun to take it back by hand. A yes now, and that could never end.
    let stage = Stage::new();
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    let start = id(&steps()).unwrap();
    run(stage.ledger.set_state(&start, OperationState::Undoing)).unwrap();
    assert_eq!(run(trials.trying(&ana())), Ok(None));

    let stage = Stage::new();
    changes(&stage, &tries_a_shared_version());
    let trials = stage.program();
    assert_eq!(run(trials.trying(&ana())), Ok(None));
    let answer = run(trials.start(&ana(), &steps()));
    assert_eq!(answer, Err(Problem::OtherTrial));
}

/// Once a version is shared, somebody else can try it too. The epochs of two people can be the same.
#[test]
fn nobody_is_shown_the_trial_of_somebody_else() {
    let stage = Stage::new();
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    let other = person("pupil-2");
    let start = AccessChange::StartTrial {
        version: steps(),
        until: school_time().plus(WEEK),
        copies: None,
    };
    let now = school_time();
    run(stage.live.change_access(&World::Live, &other, &start, now)).unwrap();
    let epochs = [&ana(), &other].map(|who| stage.row(who).stored_trial().unwrap().epoch);
    assert_eq!(epochs[0], epochs[1]);
    assert_eq!(run(trials.trying(&other)), Ok(None));
    assert!(run(trials.trying(&ana())).unwrap().is_some());
}

fn damaged() -> Operation {
    Operation {
        id: operation("damaged"),
        kind: KIND.to_owned(),
        input: json!("what is this?"),
        steps: vec![],
        state: OperationState::Open,
    }
}

/// So the program finds each start that was cut off or had to wait.
#[test]
fn a_start_that_is_not_done_is_on_the_list() {
    for (number, name) in calls_of_a_start().iter().enumerate() {
        let stage = Stage::new();
        run(stage.ledger.add_operation(&damaged())).unwrap();
        stage.outside.trouble(number, Trouble::CrashBefore);
        assert_eq!(play(stage.program().start(&ana(), &steps())), None);
        let start = id(&steps()).unwrap();
        let is_open = stage.open().iter().any(|one| one.id == start);
        let list: Vec<_> = is_open.then(steps).into_iter().collect();
        let waiting = || run(stage.program().waiting());
        assert_eq!(waiting(), Ok(list), "it ended before call {number}, {name}");
        assert!(run(stage.program().start(&ana(), &steps())).is_ok());
        assert_eq!(waiting(), Ok(vec![]), "{name}");
    }
}

#[test]
fn a_start_that_cannot_be_read_stops_nobody() {
    let stage = Stage::new();
    run(stage.ledger.add_operation(&damaged())).unwrap();
    let answer = run(stage.program().start(&ana(), &steps()));
    assert!(matches!(answer, Ok(Stands::Trying(_))), "{answer:?}");
}

/// Also between the first look and the moment when the ledger knows of the start.
#[test]
fn each_person_starts_one_wish_at_a_time() {
    let stage = Stage::with_plans();
    let trials = stage.program();
    let (ana, steps, plans) = (ana(), steps(), plans());
    let mut first = Box::pin(trials.start(&ana, &steps));
    let mut context = Context::from_waker(Waker::noop());
    let turns = &stage.outside.turns;
    turns.hold(true);
    assert!(first.as_mut().poll(&mut context).is_pending());
    turns.let_go(0);
    assert!(first.as_mut().poll(&mut context).is_pending());
    turns.hold(false);

    assert!(stage.open().is_empty());
    let other = run(trials.start(&ana, &plans));
    assert_eq!(other, Err(Problem::OtherTrial));
    let same = run(trials.start(&ana, &steps));
    assert!(matches!(same, Err(Problem::Later { .. })), "{same:?}");
    // It hinders nobody else, and it ends with the one who waits for it.
    let nobodys = run(trials.start(&person("pupil-2"), &steps));
    assert_eq!(nobodys, Err(Problem::NoSuchWish));
    drop(first);
    let after = run(trials.start(&ana, &plans));
    assert!(matches!(after, Ok(Stands::Trying(_))), "{after:?}");
}

/// `why` is for whoever runs this. The builder is asked too, and its own text for trouble names no reason.
#[test]
fn a_start_that_waits_keeps_the_reason() {
    let mut waits = 0;
    for (number, name) in calls_of_a_start().into_iter().enumerate() {
        let stage = Stage::new();
        stage.outside.trouble(number, Trouble::Lost);
        if let Err(problem) = run(stage.program().start(&ana(), &steps())) {
            let Problem::Later { why, .. } = problem else {
                panic!("call {number}, {name}: {problem:?}")
            };
            assert!(why.contains("a planned lost answer"), "{name}: {why}");
            waits += 1;
        }
    }
    assert!(waits > 0);
}

/// Ana moved while the trial began, so the wish ends and its build goes away. Something fails right there, and
/// they come back to the app that the wish was built on, before the next `tidy`. The app fits again then, but a
/// trial now would be one of a version that nobody can open, and a yes to it would stop every update.
#[test]
fn a_wish_that_has_lost_its_build_never_begins_a_trial() {
    let moves_before_the_trial = |stage: &Stage| {
        let calls = calls_of_a_start();
        let begins = calls.iter().position(|name| *name == "change_access");
        let here = stage.clone();
        stage
            .outside
            .before(begins.unwrap(), move || here.move_ana());
    };
    let calls = {
        let stage = Stage::new();
        moves_before_the_trial(&stage);
        let answer = run(stage.program().start(&ana(), &steps()));
        assert_eq!(answer, Err(Problem::Changed));
        stage.outside.calls()
    };
    let retired = calls.iter().rposition(|name| *name == "retire").unwrap();
    for (number, name) in calls.iter().enumerate().skip(retired) {
        for what in TROUBLE {
            let why = format!("{what:?} at call {number}, {name}");
            let stage = Stage::new();
            moves_before_the_trial(&stage);
            stage.outside.trouble(number, what);
            let _told = play(stage.program().start(&ana(), &steps()));
            changes(&stage, &AccessChange::MoveTo(AppVersion::Main));
            let has_build = stage.record("steps").build.is_some();
            assert_eq!(run(stage.program().tidy()), Ok(()), "{why}");
            if has_build {
                // Nothing was removed yet, so the wish still fits.
                stage.is_trying(&why);
            } else {
                stage.is_ended(WishState::NotBuilt, &why);
            }
        }
    }
}
