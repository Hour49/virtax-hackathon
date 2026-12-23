//! The fake ledger, clock and IDs.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use yours_core::ids::OperationId;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::system::Clock;
use yours_testkit::build::{asked, at};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::{run, suite};

#[test]
fn the_fake_passes_the_suite() {
    run(suite::ledger::run(async || {
        let rows = FakeLedger::default();
        suite::ledger::Setup {
            open: Box::new(move || {
                let again: Arc<dyn Ledger> = Arc::new(rows.open_again());
                Box::pin(async { again })
            }),
        }
    }));
}

#[test]
fn a_failed_write_may_be_stored() {
    for (fault, stored) in [(LedgerFault::Fails, 0), (LedgerFault::FailsButDone, 1)] {
        run(async {
            let ledger = FakeLedger::default();
            ledger.faults.next(LedgerCall::Save, fault);
            ledger.save_version(&asked("steps")).await.unwrap_err();
            assert_eq!(ledger.versions().await.unwrap().len(), stored);
        });
    }
}

#[test]
fn a_damaged_row_is_an_error() {
    let ledger = FakeLedger::default();
    ledger.faults.next(LedgerCall::Read, LedgerFault::Damaged);
    let read = run(ledger.versions());
    assert!(matches!(read, Err(LedgerError::Damaged { .. })));
}

#[test]
fn time_moves_only_when_told_and_ids_repeat_in_every_test() {
    let clock = FakeClock::new(at(100));
    clock.pass(5);
    assert_eq!(clock.now(), at(105));
    clock.set(at(1));
    assert_eq!(clock.now(), at(1));

    let (one, other) = (FakeIds::default(), FakeIds::default());
    let first = OperationId::random(&one);
    assert_eq!(first, OperationId::random(&other));
    assert_ne!(first, OperationId::random(&one));
}
