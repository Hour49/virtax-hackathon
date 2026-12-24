//! A save is never given up, but the doorman hangs up on it. In a test world, what the app shows then must not
//! count against its version (spec 02, "Never for a save").
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
#[path = "support/held.rs"]
mod held;
mod support;

use held::Held;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use support::*;
use yours_access::{Access, Error, Output, Watched};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_testkit::build::machine;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;

struct Stage {
    rig: Rig,
    store: Arc<Held<FakeLive>>,
    ledger: Arc<Held<FakeLedger>>,
    access: Access,
    is_up: Arc<AtomicBool>,
}

/// A watched page, and a save that waits for the ledger, or for the store.
fn stage(ledger_stands_still: bool) -> Stage {
    let mut rig = Rig::current();
    rig.op = message("teacher-1");
    let store = Held::new(&rig.live, !ledger_stands_still);
    let ledger = Held::new(&rig.ledger, ledger_stands_still);
    let clock = rig.clock.clone();
    let access = Access::new(key(), clock, ledger.clone(), store.clone(), vec![]);
    access.open_watched(rig.pages[0].clone(), 10).unwrap();
    Stage {
        rig,
        store,
        ledger,
        access,
        is_up: Arc::default(),
    }
}

impl Stage {
    fn saves<'a>(&'a self, from: &'a MachineId) -> Answer<'a, Output, Error> {
        let is_up = self.is_up.clone();
        let time = std::future::poll_fn(move |_| match is_up.load(Ordering::SeqCst) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        });
        let (wire, operation) = (self.rig.wire.as_ref(), &self.rig.op);
        self.access
            .execute_within(from, wire, operation, Box::pin(time))
    }

    fn time_is_up(&self) {
        self.is_up.store(true, Ordering::SeqCst);
    }

    fn ends(&self) -> Watched {
        self.access.end_watched(&self.rig.pass.request).unwrap()
    }
}

fn waits(save: &mut Answer<'_, Output, Error>) {
    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(save.as_mut().poll(&mut context), Poll::Pending);
}

/// It never got to the store, so nobody counted it as uncertain either.
#[test]
fn a_save_that_the_doorman_ended_while_the_ledger_stood_still_was_our_failure() {
    let stage = stage(true);
    let mut save = stage.saves(&stage.rig.caller);
    waits(&mut save);
    stage.time_is_up();
    waits(&mut save);
    drop(save);
    let watched = stage.ends();
    assert_eq!(watched.failure, Some(Error::TookTooLong));
    assert!(!watched.save_uncertain);
}

#[test]
fn a_save_that_the_doorman_ended_while_the_store_stood_still_stays_uncertain() {
    let stage = stage(false);
    stage.time_is_up();
    let mut save = stage.saves(&stage.rig.caller);
    waits(&mut save);
    drop(save);
    assert!(stage.ends().save_uncertain);
}

/// The app got its answer, so its page counts.
#[test]
fn a_late_save_that_got_its_answer_is_no_failure() {
    let stage = stage(true);
    stage.time_is_up();
    let mut save = stage.saves(&stage.rig.caller);
    waits(&mut save);
    stage.ledger.let_go();
    stage.store.let_go();
    let mut context = Context::from_waker(Waker::noop());
    let saved = save.as_mut().poll(&mut context);
    assert!(matches!(saved, Poll::Ready(Ok(_))), "{saved:?}");
    let watched = stage.ends();
    assert_eq!(watched.failure, None);
    assert!(!watched.save_uncertain);
}

/// Otherwise a version could hang up at once, and each page that it breaks would be our fault.
#[test]
fn a_version_that_hangs_up_before_the_time_is_over_can_not_blame_us() {
    let stage = stage(true);
    let mut save = stage.saves(&stage.rig.caller);
    waits(&mut save);
    drop(save);
    stage.time_is_up();
    assert_eq!(stage.ends().failure, None);
}

#[test]
fn a_late_save_of_another_machine_says_nothing_about_this_page() {
    let stage = stage(true);
    let other = machine("machine-2");
    stage.time_is_up();
    let mut save = stage.saves(&other);
    waits(&mut save);
    drop(save);
    assert_eq!(stage.ends().failure, None);
}
