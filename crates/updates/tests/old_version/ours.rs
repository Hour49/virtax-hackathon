//! Our own failures, and a program that ends in the middle.

use crate::stage::{App, Ends, OF_A_WORLD, Stage};
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::OldVersionSafety::Safe;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::Places;

/// One world at a time. Beside others, all worlds are asked again (`side_by_side`), and a failure that is planned
/// once is over then.
fn one_after_the_other() -> Stage {
    Stage::new(|plan| plan.room = OF_A_WORLD)
}

fn store_failed() -> VisitError {
    let why = "planned".to_owned();
    StoreError::Failed { why }.into()
}

#[test]
fn a_store_that_fails_is_our_own_failure() {
    for call in [
        LiveCall::OpenGate,
        LiveCall::Migrate,
        LiveCall::Everyone,
        LiveCall::Switch,
        LiveCall::ChangeAccess,
    ] {
        for fault in [LiveFault::Fails, LiveFault::Lost] {
            let stage = one_after_the_other();
            stage.live.faults.next(call, fault);
            stage.assert_ours();
            assert_eq!(stage.live.faults.left(), 0, "{call:?} was never asked");
        }
    }
    let stage = Stage::new(|_| {});
    stage
        .ledger
        .faults
        .next(LedgerCall::Read, LedgerFault::Fails);
    stage.assert_ours();
}

#[test]
fn a_fleet_that_fails_is_our_own_failure() {
    for fault in [FleetFault::Full, FleetFault::Lost, FleetFault::LostButDone] {
        let stage = one_after_the_other();
        stage.fleet.faults.next(FleetCall::CopyWorld, fault);
        stage.assert_ours();
    }
}

/// It costs nobody their version, wherever it happens. The run knows what a machine that is gone means.
#[test]
fn a_failure_in_a_check_or_a_visit_is_passed_on() {
    let why = || "planned".to_owned();
    for error in [
        store_failed(),
        VisitError::NotATest,
        DialError::NotReached { why: why() }.into(),
    ] {
        let expected = Err(CheckError::Visit(error.clone()));
        for half in [0, 1] {
            for check in ["/own", "/owner-old", "/owner-new"] {
                let ends = Ends::Error(error.clone().into());
                let stage = Stage::new(|plan| plan.ends.push((half, check, ends)));
                assert_eq!(stage.answer(), expected, "{check} in half {half}");
            }
            for app in [App::Old, App::New] {
                let stage = Stage::new(|plan| plan.page = Some((half, app, Err(error.clone()))));
                assert_eq!(stage.answer(), expected, "{app:?} in half {half}");
            }
        }
    }
}

/// "After an answer they are gone": so without that there is no answer. The end of the update finds them.
#[test]
fn a_world_that_cannot_be_removed_leaves_no_answer() {
    let stage = one_after_the_other();
    stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
    let ended = stage.test(Places::default()).unwrap();
    assert!(
        matches!(ended, Err(CheckError::Visit(VisitError::Store(_)))),
        "{ended:?}"
    );
    stage.clear_up();
    assert_eq!(stage.worlds(), 0);
}

/// Its worlds are made for the update, so its end finds them, also half made. The live system does not
/// notice anything.
#[test]
fn wherever_the_program_ends_the_end_of_the_update_removes_all() {
    let mut left = 0;
    for place in 1..2000 {
        let stage = Stage::new(|_| {});
        if let Some(ended) = stage.test(Places::ending_at(place)) {
            assert_eq!(ended, Ok(Some(Safe)));
            assert!(left > 10, "it was cut off in the middle {left} times");
            return;
        }
        left += stage.worlds();
        stage.clear_up();
        assert_eq!(stage.worlds(), 0, "place {place}");
        stage.assert_live_as_before();
    }
    panic!("it never comes to an end");
}

/// It answers each page just in time. Nobody knows then if it is safe, and the update doesn't wait for 200 of them.
#[test]
fn a_check_on_a_slow_old_version_ends_after_two_minutes() {
    let stage = Stage::new(|plan| {
        plan.slow_own_check = Some(200);
        plan.room = crate::stage::OF_A_WORLD;
    });
    stage.assert_unknown();
    let opened = stage.opened.lock().unwrap().clone();
    let most = 120 / crate::outside::SLOW_PAGE + 1;
    assert!(!opened.is_empty());
    assert!(opened.iter().all(|pages| *pages <= most), "{opened:?}");
}
