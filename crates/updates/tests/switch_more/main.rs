//! What the tests in `tests/switch` leave open: calls that meet each other, and what a switch does by
//! itself before it says `NotOver`. It uses their stage.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod ledger;
#[allow(dead_code)]
#[path = "../switch/outside.rs"]
mod outside;
mod room;
#[allow(dead_code)]
#[path = "../switch/stage.rs"]
mod stage;

use ledger::SlowLedger;
use outside::Limit;
use stage::{Going, Stage};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use yours_core::access::PersonAccess;
use yours_core::operation::{NoHook, RunError, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::AccessChange;
use yours_core::serves::{Serves, World};
use yours_core::version::{UpdateRecord, UpdateState};
use yours_testkit::build::{operation, person, school_time, update, version};
use yours_testkit::fleet::{FleetCall, FleetFault, private};
use yours_testkit::gate::FakeGate;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::live_database::{DatabaseCall, DatabaseFault};
use yours_testkit::places::Places;
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::pause::OnePause;
use yours_updates::switch::{Ended, Parts, SwitchFailed, Switcher};

/// The first program ends at this place. `false`: it came to its end before.
fn cut_off(stage: &Stage, place: usize) -> bool {
    let program = stage.program(Places::ending_at(place));
    drop(Going::new(program.switcher.switch(&stage.order)).go_on());
    program.places.passed() >= place
}

/// Its steps are still in the ledger, and two switches would open each other's gates.
#[test]
fn no_switch_begins_before_the_one_that_was_cut_off_is_ended() {
    let stage = Stage::new();
    assert!(cut_off(&stage, 12));
    let next = UpdateRecord {
        id: update("update-2"),
        state: UpdateState::Ready,
        switch: None,
        ..stage.record()
    };
    run(stage.ledger.save_update(&next)).unwrap();
    let mut order = stage.order.clone();
    order.update = next.id.clone();
    order.operation = operation("the-next-switch");
    let program = stage.restart(Places::default());
    let refused = run(program.switcher.switch(&order));
    assert_eq!(refused, Err(SwitchFailed::Run(RunError::AlreadyRunning)));
    assert_eq!(program.places.passed(), 0, "something was done");
    assert_eq!(run(stage.ledger.update(&next.id)), Ok(Some(next)));
    assert!(!stage.check(&stage.repair()));
}

/// The repair has read that there is nothing to repair, and does not know it yet. If a switch began
/// now, the repair would let pages in between its steps.
#[test]
fn nothing_begins_while_a_repair_looks_for_work() {
    let stage = Stage::new();
    let slow = Arc::new(SlowLedger {
        inner: stage.ledger.clone(),
        is_slow: true.into(),
    });
    let (gate, one_pause) = (Arc::new(FakeGate::default()), OnePause::default());
    let switcher = Switcher::new(Parts {
        runner: Arc::new(Runner::new(slow.clone(), Arc::new(NoHook))),
        ledger: slow.clone(),
        live: stage.live.clone(),
        release: stage.live.clone(),
        pages: gate.clone(),
        points: stage.database.clone(),
        database: stage.database.clone(),
        fleet: stage.fleet.clone(),
        yeses: stage.yeses.clone(),
        limit: Arc::new(Limit(Arc::default())),
        one_pause: one_pause.clone(),
    });
    let mut repair = Going::new(switcher.recover());
    assert!(repair.go_on().is_none());
    assert!(one_pause.take().is_none(), "a copy can begin");
    assert!(run(switcher.switch(&stage.order)).is_err());
    assert_eq!(run(switcher.recover()), Err(RunError::AlreadyRunning));
    assert_eq!(stage.record().state, UpdateState::Ready);
    assert_eq!(repair.go_on(), Some(Ok(None)));

    // A copy that has the pause does not stop a repair, and may end before it.
    let copy = one_pause.take().unwrap();
    slow.is_slow.store(true, Ordering::Relaxed);
    let mut repair = Going::new(switcher.recover());
    assert!(repair.go_on().is_none());
    drop(copy);
    let refused = run(switcher.switch(&stage.order));
    assert_eq!(refused, Err(SwitchFailed::Run(RunError::AlreadyRunning)));
    assert_eq!(repair.go_on(), Some(Ok(None)));
    assert_eq!(run(switcher.switch(&stage.order)), Ok(Ended::NewRelease));
}

/// "`NotOver` comes only if that gives no clear answer either": one lost answer is no reason to wait
/// for somebody who calls `recover`, while everybody waits for their pages.
#[test]
fn one_lost_answer_does_not_leave_it_open() {
    for (call, is_new) in [
        (LiveCall::CloseGate, false),
        (LiveCall::Migrate, false),
        (LiveCall::OpenGate, true),
    ] {
        let stage = Stage::new();
        stage.live.faults.next(call, LiveFault::Lost);
        let program = stage.program(Places::default());
        let ended = run(program.switcher.switch(&stage.order)).unwrap();
        assert_eq!(ended == Ended::NewRelease, is_new, "{call:?}: {ended:?}");
        assert_eq!(stage.check(&program), is_new);
    }
    let stage = Stage::new();
    stage
        .live
        .faults
        .next(LiveCall::Migrate, LiveFault::Refuses);
    let faults = &stage.database.faults;
    faults.next(DatabaseCall::GoBack, DatabaseFault::Fails);
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order)).unwrap();
    assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
    assert!(!stage.check(&program));
}

/// One `lease` gives up after 5 seconds, and a start may take 30.
#[test]
fn it_waits_for_a_main_app_that_starts_slowly() {
    let stage = Stage::new();
    for _ in 0..6 {
        let still = FleetFault::StillStarting;
        stage.fleet.faults.next(FleetCall::Lease, still);
    }
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order));
    assert_eq!(ended, Ok(Ended::NewRelease));
    let calls = program.places.calls();
    let asked = calls.iter().filter(|call| *call == "lease").count();
    assert_eq!(asked, 7, "all in one go");
    assert!(stage.check(&program));
}

#[test]
fn a_repair_never_sends_a_switch_again() {
    for place in 1.. {
        let stage = Stage::new();
        if !cut_off(&stage, place) {
            break;
        }
        let program = stage.restart(Places::default());
        run(program.switcher.recover()).unwrap();
        let calls = program.places.calls();
        for never in ["hold pages", "take a point", "migrate", "switch"] {
            assert!(!calls.contains(&never.to_owned()), "{place}: {calls:?}");
        }
    }
}

/// The clearing up failed, and people have been back in for a while.
#[test]
fn clearing_up_later_leaves_what_people_use_by_then() {
    let stage = Stage::new();
    for _ in 0..2 {
        let (call, fault) = (PlatformCall::RemovePoint, PlatformFault::NotNow);
        stage.platform.faults.next(call, fault);
    }
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order)).unwrap();
    assert!(matches!(ended, Ended::NotOver { .. }), "{ended:?}");

    let try_it = AccessChange::StartTrial {
        version: version("draft"),
        until: school_time().plus(3600),
        copies: None,
    };
    stage.change("pupil-5", try_it).unwrap();
    let access = stage.access();
    let epoch_of = |name: &str| access[&person(name)].clone();
    let trial: PersonAccess = epoch_of("pupil-5");
    let trial = trial.stored_trial().unwrap().epoch;
    let forks: [Serves; 2] = [
        private(
            &version("notes"),
            &person("pupil-3"),
            epoch_of("pupil-3").epoch(),
        ),
        private(&version("draft"), &person("pupil-5"), trial),
    ];
    for fork in &forks {
        drop(run(stage.fleet.lease(&World::Live, fork)).unwrap());
    }
    let ended = run(program.switcher.recover());
    assert_eq!(ended, Ok(Some(Ended::NewRelease)));
    for fork in &forks {
        assert!(stage.machines().contains(fork), "{fork:?}");
    }
    assert_eq!(stage.ways_back(), 0);
}
