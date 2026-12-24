//! The fake ledger, clock and IDs.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use yours_core::ids::OperationId;
use yours_core::ports::ledger::{Change, Ledger, LedgerError, TRIES, change_version};
use yours_core::ports::system::Clock;
use yours_core::version::{Sharing, VersionRecord, WishState};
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

/// `decide` is asked after the row was read and before it is written, so here somebody else comes in between.
fn while_somebody_else_works(times: usize) -> (Result<Change, LedgerError>, usize, VersionRecord) {
    let ledger = FakeLedger::default();
    let row = asked("steps");
    run(ledger.replace_version(None, &row)).unwrap();
    let asked = AtomicUsize::new(0);
    let decide = |now: &VersionRecord| {
        let number = asked.fetch_add(1, Ordering::Relaxed);
        if number < times {
            let mut other = now.clone();
            (other.sharing, other.state) = match number % 2 {
                0 => (Sharing::Shared, now.state),
                _ => (Sharing::Candidate, WishState::Accepted),
            };
            run(ledger.save_version(&other)).unwrap();
        }
        let cannot_start = true;
        Some(VersionRecord {
            cannot_start,
            ..now.clone()
        })
    };
    let answer = run(change_version(&ledger, row.clone(), decide));
    let row = run(ledger.version(&row.id)).unwrap().unwrap();
    (answer, asked.into_inner(), row)
}

#[test]
fn two_changes_in_a_row_and_our_own_all_count() {
    let (answer, asked, row) = while_somebody_else_works(2);
    assert_eq!((answer, asked), (Ok(Change::Stored), 3));
    let says = (row.sharing, row.state, row.cannot_start);
    assert_eq!(says, (Sharing::Candidate, WishState::Accepted, true));
}

/// Nobody waits for ever, and what the others wrote stays.
#[test]
fn a_row_that_changes_all_the_time_is_given_up() {
    let (answer, asked, row) = while_somebody_else_works(TRIES - 1);
    assert_eq!((answer, asked), (Ok(Change::Stored), TRIES));
    assert!(row.cannot_start);
    let (answer, asked, row) = while_somebody_else_works(usize::MAX);
    assert_eq!((answer, asked), (Err(LedgerError::Changed), TRIES));
    assert!(!row.cannot_start);
}

#[test]
fn a_change_that_is_not_needed_any_more_writes_nothing() {
    let ledger = FakeLedger::default();
    let mut row = asked("steps");
    let read = row.clone();
    row.state = WishState::Accepted;
    run(ledger.save_version(&row)).unwrap();
    let decide = |now: &VersionRecord| {
        (now.state == WishState::Asked).then(|| VersionRecord {
            state: WishState::Refused,
            ..now.clone()
        })
    };
    let answer = run(change_version(&ledger, read, decide));
    assert_eq!(answer, Ok(Change::NotNeeded(Box::new(row.clone()))));
    assert_eq!(run(ledger.versions()), Ok(vec![row]));
}
