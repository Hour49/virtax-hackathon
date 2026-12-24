//! The one moment that decides, and answers that don't come.

use crate::outside::{Places, Strange};
use crate::stage::{Going, Program, SWITCH, Stage};
use yours_core::operation::{Operation, OperationState};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{Gate, LiveStore, ReleaseState, StoreError, Switch, SwitchError};
use yours_core::serves::World;
use yours_core::version::{UpdateRecord, UpdateState};
use yours_testkit::build::{main_app, operation, release, update};
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::live_database::{DatabaseCall, DatabaseFault};
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::copy;
use yours_updates::switch::{Ended, SwitchFailed};

fn switched(stage: &Stage) -> (Program, Ended) {
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order)).unwrap();
    (program, ended)
}

#[track_caller]
fn is_old(ended: &Ended) {
    assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
}

#[track_caller]
fn is_not_over(ended: &Ended) {
    assert!(matches!(ended, Ended::NotOver { .. }), "{ended:?}");
}

/// Nobody gets in, and everything is still there to go either way.
#[track_caller]
fn nothing_is_decided(stage: &Stage, program: &Program) {
    assert!(program.pages.gate.is_closed(), "pages were let in");
    assert_eq!(run(stage.live.gate(&World::Live)), Ok(Gate::Closed));
    assert_eq!(stage.ways_back(), 1, "the way back is gone");
    assert_eq!(stage.times_back(), 0, "it went back");
    let calls = program.places.calls.lock().unwrap();
    assert!(!calls.contains(&"retire".to_owned()), "{calls:?}");
}

#[test]
fn a_switch_moves_everybody() {
    let stage = Stage::new();
    let (program, ended) = switched(&stage);
    assert_eq!(ended, Ended::NewRelease);
    assert!(stage.check(&program));
    assert_eq!(stage.times_back(), 0);
}

#[test]
fn a_switch_whose_answer_is_lost_still_counts() {
    for fault in [LiveFault::LostButDone, LiveFault::Late] {
        let stage = Stage::new();
        stage.live.faults.next(LiveCall::Switch, fault);
        let (program, ended) = switched(&stage);
        assert_eq!(ended, Ended::NewRelease, "{fault:?}");
        assert!(stage.check(&program));
    }
}

#[test]
fn a_switch_that_did_not_happen_is_taken_back() {
    for fault in [LiveFault::Fails, LiveFault::Lost] {
        let stage = Stage::new();
        stage.live.faults.next(LiveCall::Switch, fault);
        let (program, ended) = switched(&stage);
        is_old(&ended);
        assert!(!stage.check(&program), "{fault:?}");
        assert_eq!(stage.times_back(), 1);
    }
}

/// The connection breaks during the commit, and the first look gets no answer either. Then the
/// switch lands.
#[test]
fn nothing_is_undone_before_the_database_has_answered() {
    for look in [LiveFault::Lost, LiveFault::Fails] {
        let stage = Stage::new();
        stage.live.faults.next(LiveCall::Switch, LiveFault::Late);
        // More looks than anybody takes in one go.
        for _ in 0..20 {
            stage.live.faults.next(LiveCall::Live, look);
        }
        let (program, ended) = switched(&stage);
        is_not_over(&ended);
        assert!(program.pages.gate.is_closed(), "pages were let in");
        assert_eq!(stage.times_back(), 0);

        // A restart that hears nothing changes nothing.
        let program = stage.restart(Places::default());
        let _ = run(program.switcher.recover());
        assert!(program.pages.gate.is_closed());
        assert_eq!(stage.times_back(), 0);

        while run(stage.live.live(&World::Live)).is_err() {}
        nothing_is_decided(&stage, &program);
        let program = stage.repair();
        assert!(stage.check(&program), "a switch was undone");
    }
}

/// The tests above are worth something only if the fake acts like Postgres here. The same things in
/// the same order, on the real one: `lost_commit_and_early_read_reconcile_the_late_switch_without_
/// reverting` in `crates/adapters/postgres/tests/cases/concurrency.rs`.
#[test]
fn a_late_commit_is_the_same_on_the_fake_and_on_postgres() {
    let stage = Stage::new();
    let (live, world) = (&stage.live, World::Live);
    run(live.close_gate(&world)).unwrap();
    let people = stage.before.iter();
    let plan = Switch {
        operation: operation(SWITCH),
        from: release("release-1"),
        to: release("release-2"),
        people: people
            .map(|(id, access)| (id.clone(), access.version().clone()))
            .collect(),
    };
    live.faults.next(LiveCall::Switch, LiveFault::Late);
    let lost = run(live.switch(&world, &plan));
    assert!(matches!(
        lost,
        Err(SwitchError::Store(StoreError::Unknown { .. }))
    ));
    let early = run(live.everyone(&world)).unwrap();
    assert!(early.iter().all(|(id, access)| *access == stage.before[id]));
    let now = run(live.live(&world)).unwrap();
    assert_eq!(now.release, plan.to, "the look waits for the commit");
    assert_eq!(now.last_switch, Some(plan.operation.clone()));
    assert_eq!(
        run(live.switch(&world, &plan)),
        Err(SwitchError::OtherRelease)
    );
    assert_eq!(run(live.live(&world)), Ok(now));
    assert_ne!(stage.access(), stage.before);
}

#[test]
fn another_release_is_live_through_our_own_switch() {
    let stage = Stage::new();
    *stage.strange.lock().unwrap() = Some(Strange::SaysOtherRelease);
    let (program, ended) = switched(&stage);
    assert_eq!(ended, Ended::NewRelease);
    assert!(stage.check(&program));
}

/// Another release is live, and nobody knows why. Then nobody may touch anything.
#[test]
fn a_switch_that_is_not_ours_is_for_the_owner() {
    let stage = Stage::new();
    *stage.strange.lock().unwrap() = Some(Strange::SomebodyElses);
    let (program, ended) = switched(&stage);
    is_not_over(&ended);
    nothing_is_decided(&stage, &program);
    for _ in 0..2 {
        let program = stage.restart(Places::default());
        is_not_over(&run(program.switcher.recover()).unwrap().unwrap());
        nothing_is_decided(&stage, &program);
    }
}

#[test]
fn a_failure_before_the_switch_leaves_the_app_as_it_was() {
    use LiveFault::{Fails, Late, Lost, LostButDone};
    for call in [LiveCall::CloseGate, LiveCall::Migrate] {
        for fault in [Fails, Lost, LostButDone, Late] {
            // It may find out that it happened and go on, or go back.
            ends_whole(|stage| stage.live.faults.next(call, fault), fault == Fails);
        }
    }
    let faults = [
        PlatformFault::NotNow,
        PlatformFault::Full,
        PlatformFault::Lost,
        PlatformFault::LostButDone,
    ];
    for call in [PlatformCall::Capture, PlatformCall::PointReady] {
        for fault in faults {
            let fails = !matches!(fault, PlatformFault::Lost | PlatformFault::LostButDone);
            ends_whole(|stage| stage.platform.faults.next(call, fault), fails);
        }
    }
    ends_whole(
        |stage| stage.live.faults.next(LiveCall::Everyone, Fails),
        true,
    );
}

fn ends_whole(plan: impl Fn(&Stage), goes_back: bool) {
    let stage = Stage::new();
    plan(&stage);
    let (mut program, ended) = switched(&stage);
    if matches!(ended, Ended::NotOver { .. }) {
        assert!(program.pages.gate.is_closed());
        program = stage.repair();
    }
    let is_new = stage.check(&program);
    assert!(!(goes_back && is_new));
}

#[test]
fn a_way_back_that_fails_is_tried_again() {
    for fault in [
        DatabaseFault::Fails,
        DatabaseFault::Lost,
        DatabaseFault::LostButDone,
    ] {
        let stage = Stage::new();
        stage.live.faults.next(LiveCall::Migrate, LiveFault::Fails);
        stage.database.faults.next(DatabaseCall::GoBack, fault);
        let (mut program, ended) = switched(&stage);
        if matches!(ended, Ended::NotOver { .. }) {
            // The database still has half of the changes.
            assert!(program.pages.gate.is_closed(), "{fault:?}");
            assert_eq!(run(stage.live.gate(&World::Live)), Ok(Gate::Closed));
            assert_eq!(stage.ways_back(), 1, "{fault:?}");
            program = stage.repair();
        }
        assert!(!stage.check(&program));
    }
}

/// From here on it only goes forward, whatever fails.
#[test]
fn a_failure_after_the_switch_never_goes_back() {
    use FleetFault::{CannotStart, Full, StillStarting};
    for fault in [Full, CannotStart, StillStarting, FleetFault::Lost] {
        let stage = Stage::new();
        // It may try again, but not for ever.
        for _ in 0..20 {
            stage.fleet.faults.next(FleetCall::Lease, fault);
        }
        let (program, ended) = switched(&stage);
        is_not_over(&ended);
        assert!(stage.is_switched());
        assert!(program.pages.gate.is_closed(), "there is no app to go to");
        assert_eq!(stage.times_back(), 0);
        while stage.fleet.faults.left() > 0 {
            let main = main_app("release-2");
            drop(run(stage.fleet.lease(&World::Live, &main)));
        }
        assert!(stage.check(&stage.repair()), "{fault:?}");
    }
    for fault in [
        LiveFault::Fails,
        LiveFault::Lost,
        LiveFault::LostButDone,
        LiveFault::Late,
    ] {
        let stage = Stage::new();
        stage.live.faults.next(LiveCall::OpenGate, fault);
        let (mut program, ended) = switched(&stage);
        if matches!(ended, Ended::NotOver { .. }) {
            program = stage.repair();
        }
        assert!(stage.check(&program), "{fault:?}");
    }
}

#[test]
fn an_update_that_is_not_ready_is_not_touched() {
    let stage = Stage::new();
    let mut order = stage.order.clone();
    order.update = update("another");
    let program = stage.program(Places::default());
    assert!(run(program.switcher.switch(&order)).is_err());
    let id = &stage.order.update;
    let ready = run(stage.ledger.update(id)).unwrap().unwrap();
    for state in [
        UpdateState::VersionsTested,
        UpdateState::Stopped,
        UpdateState::Done,
    ] {
        let record = UpdateRecord {
            state,
            ..ready.clone()
        };
        run(stage.ledger.save_update(&record)).unwrap();
        assert!(run(program.switcher.switch(&stage.order)).is_err());
        assert_eq!(stage.record().state, state);
    }
    assert_eq!(*program.places.calls.lock().unwrap(), Vec::<String>::new());
    assert!(!program.pages.gate.is_closed());
    assert_eq!(run(stage.ledger.open_operations()).unwrap(), vec![]);
}

#[test]
fn a_ledger_that_fails_keeps_the_gates_as_after_a_crash() {
    for call in [LedgerCall::Save, LedgerCall::SaveOperation] {
        for fault in [LedgerFault::Fails, LedgerFault::FailsButDone] {
            let stage = Stage::new();
            stage.ledger.faults.next(call, fault);
            let program = stage.program(Places::default());
            let _ = run(program.switcher.switch(&stage.order));
            let program = stage.repair();
            if stage.record().state == UpdateState::Ready {
                // It had not begun.
                assert!(!program.pages.gate.is_closed());
                assert_eq!(stage.access(), stage.before);
                assert_eq!(run(stage.ledger.open_operations()).unwrap(), vec![]);
            } else {
                stage.check(&program);
            }
        }
    }
}

/// The database has one gate. Whoever is done first would open it for the other one too.
#[test]
fn no_switch_begins_while_a_copy_pauses_saving() {
    let stage = Stage::new();
    let program = stage.program(Places::default());
    let paused = |answer| assert_eq!(answer, Err(SwitchFailed::Paused));

    let copy = program.one_pause.take().unwrap();
    paused(run(program.switcher.switch(&stage.order)));
    drop(copy);

    // One that was cut off, before a restart.
    let cut_off = Operation {
        id: operation("a-copy"),
        kind: copy::KIND.to_owned(),
        input: serde_json::json!({}),
        steps: vec![],
        state: OperationState::Open,
    };
    run(stage.ledger.add_operation(&cut_off)).unwrap();
    paused(run(program.switcher.switch(&stage.order)));
    assert_eq!(program.places.passed(), 0, "something was done");
    assert!(!program.pages.gate.is_closed());
    assert_eq!(stage.record().state, UpdateState::Ready);

    run(stage.ledger.set_state(&cut_off.id, OperationState::Undone)).unwrap();
    let ended = run(program.switcher.switch(&stage.order));
    assert_eq!(ended, Ok(Ended::NewRelease));
    assert!(stage.check(&program));
}

#[test]
fn no_copy_begins_during_a_switch() {
    let stage = Stage::new();
    let program = stage.program(Places::default());
    let running = run(program.pages.gate.save());
    let mut switch = Going::new(program.switcher.switch(&stage.order));
    assert!(switch.go_on().is_none());
    assert!(program.one_pause.take().is_none());
    drop(running);
    assert_eq!(switch.go_on(), Some(Ok(Ended::NewRelease)));
    assert!(program.one_pause.take().is_some(), "it keeps the pause");
}
