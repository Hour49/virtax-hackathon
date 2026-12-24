//! The suite for `PageGate`. A gate that closes too early lets a page save while an update changes
//! the database, one that waits for a hostile page makes everybody miss the update, and one that forgets
//! somebody keeps them waiting. While a copy is taken, one that lets a save through makes the database
//! refuse it, although it could have waited.

use super::cases;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Waker};
use yours_core::ports::router::PageGate;

/// What the real side tests by itself.
pub const NOT_PROVEN: [&str; 3] = [
    "a page that waits too long gets a page of ours, and so does one that finds no place",
    "a page that waited goes to the version that its person has now",
    "a visitor who leaves does not keep the gate from closing",
];

/// People who open pages and save.
pub trait Visitors: Send + Sync {
    /// One more page view. It stays in the machine until `one_is_done`, or until the gate ends it. Then
    /// it asks again.
    fn one_comes(&self);
    /// One more save. It stays in the machine until `one_is_done`, or until the gate ends it.
    fn one_saves(&self);
    fn in_machines(&self) -> usize;
    /// One request in a machine gets its answer. The suite asks only while all of them are of one kind.
    fn one_is_done(&self);
    /// The time that a closing gate gives to running saves goes by.
    fn saves_take_too_long(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
    /// The short time that a hold gives to running saves goes by.
    fn hold_takes_too_long(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
    /// Done when nobody can go on by themselves.
    fn settle(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// An open gate, and nobody is there.
pub struct Setup {
    pub gate: Arc<dyn PageGate>,
    pub visitors: Arc<dyn Visitors>,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        closing_ends_page_views_and_waits_for_saves
        a_save_that_takes_too_long_does_not_keep_the_gate_open
        a_save_has_all_its_time_again_when_the_gate_opens
        a_closed_gate_holds_pages_until_it_opens
        closing_and_opening_can_be_repeated
        a_closing_that_was_given_up_leaves_the_gate_closed
        a_hold_waits_for_running_saves_and_not_for_pages
        a_save_that_takes_too_long_goes_on_and_ends_the_hold
        held_saves_go_on_once_and_pages_never_wait
        a_hold_can_be_repeated
        a_hold_that_was_given_up_still_holds
        opening_does_not_let_held_saves_go
        letting_saves_go_does_not_open_the_gate
    }
}

/// `true` when it is done. Nobody wakes it, so we ask again after each step.
fn is_done(closes: &mut Pin<Box<dyn Future<Output = ()> + Send + '_>>) -> bool {
    let mut context = Context::from_waker(Waker::noop());
    closes.as_mut().poll(&mut context).is_ready()
}

impl Setup {
    async fn come(&self, count: usize) {
        for _ in 0..count {
            self.visitors.one_comes();
        }
        self.visitors.settle().await;
    }

    async fn save(&self, count: usize) {
        for _ in 0..count {
            self.visitors.one_saves();
        }
        self.visitors.settle().await;
    }

    async fn is_done(&self) {
        self.visitors.one_is_done();
        self.visitors.settle().await;
    }
}

async fn closing_ends_page_views_and_waits_for_saves(setup: Setup) {
    setup.come(2).await;
    setup.save(2).await;
    assert_eq!(setup.visitors.in_machines(), 4);
    let mut closes = setup.gate.close();
    assert!(!is_done(&mut closes), "two saves are still in a machine");
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 2, "a page view goes on");
    // Somebody who comes now does not make it longer.
    setup.come(1).await;
    setup.save(1).await;
    assert_eq!(setup.visitors.in_machines(), 2);
    setup.is_done().await;
    assert!(!is_done(&mut closes), "one save is still in a machine");
    setup.is_done().await;
    assert!(is_done(&mut closes));
    assert_eq!(setup.visitors.in_machines(), 0);
    setup.gate.open();
    setup.visitors.settle().await;
    // The two that were ended, and the two that came later.
    assert_eq!(setup.visitors.in_machines(), 4, "somebody was forgotten");
}

async fn a_save_that_takes_too_long_does_not_keep_the_gate_open(setup: Setup) {
    setup.save(2).await;
    let mut closes = setup.gate.close();
    assert!(!is_done(&mut closes));
    setup.visitors.saves_take_too_long().await;
    // The gate may need one more look to end them, and they need a moment to go.
    let _ = is_done(&mut closes);
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 0);
    drop(closes);
    assert!(is_done(&mut setup.gate.close()));
    setup.gate.open();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 0, "a save was sent again");
}

/// The update was called off in time.
async fn a_save_has_all_its_time_again_when_the_gate_opens(setup: Setup) {
    setup.save(1).await;
    {
        let mut closes = setup.gate.close();
        assert!(!is_done(&mut closes));
    }
    setup.gate.open();
    setup.visitors.saves_take_too_long().await;
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 1);
    setup.is_done().await;
    assert_eq!(setup.visitors.in_machines(), 0);
}

async fn a_closed_gate_holds_pages_until_it_opens(setup: Setup) {
    setup.gate.close().await;
    setup.come(3).await;
    assert_eq!(setup.visitors.in_machines(), 0);
    setup.gate.open();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 3, "somebody was forgotten");
    setup.come(1).await;
    assert_eq!(setup.visitors.in_machines(), 4);
}

/// As a switch does that was interrupted and goes on.
async fn closing_and_opening_can_be_repeated(setup: Setup) {
    for _ in 0..2 {
        setup.gate.close().await;
        setup.gate.close().await;
        setup.come(1).await;
        assert_eq!(setup.visitors.in_machines(), 0);
        setup.gate.open();
        setup.gate.open();
        setup.visitors.settle().await;
        assert_eq!(setup.visitors.in_machines(), 1);
        setup.is_done().await;
    }
}

async fn a_closing_that_was_given_up_leaves_the_gate_closed(setup: Setup) {
    setup.save(1).await;
    {
        let mut closes = setup.gate.close();
        assert!(!is_done(&mut closes));
    }
    setup.come(1).await;
    assert_eq!(setup.visitors.in_machines(), 1);
    setup.is_done().await;
    assert_eq!(setup.visitors.in_machines(), 0);
    setup.gate.open();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 1);
}

/// A page that hangs is no reason to wait: it can't save.
async fn a_hold_waits_for_running_saves_and_not_for_pages(setup: Setup) {
    setup.save(1).await;
    let mut holds = setup.gate.hold_saves();
    assert!(!is_done(&mut holds), "a save is still in a machine");
    setup.is_done().await;
    assert!(is_done(&mut holds));
    setup.gate.let_saves_go();
    setup.come(2).await;
    assert!(is_done(&mut setup.gate.hold_saves()));
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 2, "a page view was ended");
}

/// For a copy, nobody is cut off.
async fn a_save_that_takes_too_long_goes_on_and_ends_the_hold(setup: Setup) {
    setup.save(2).await;
    // Also a second time, for the next copy: the time begins again.
    for _ in 0..2 {
        let mut holds = setup.gate.hold_saves();
        assert!(!is_done(&mut holds));
        setup.visitors.settle().await;
        assert!(!is_done(&mut holds));
        setup.visitors.hold_takes_too_long().await;
        assert!(is_done(&mut holds), "an app decides how long it takes");
        drop(holds);
        setup.visitors.settle().await;
        assert_eq!(setup.visitors.in_machines(), 2, "a save was cut off");
        setup.gate.let_saves_go();
        setup.visitors.settle().await;
        assert_eq!(setup.visitors.in_machines(), 2, "a save was sent again");
    }
}

async fn held_saves_go_on_once_and_pages_never_wait(setup: Setup) {
    setup.gate.hold_saves().await;
    setup.save(3).await;
    assert_eq!(setup.visitors.in_machines(), 0, "a save did not wait");
    setup.come(1).await;
    assert_eq!(setup.visitors.in_machines(), 1, "a page view waits");
    setup.is_done().await;
    setup.gate.let_saves_go();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 3, "somebody was forgotten");
    setup.save(1).await;
    assert_eq!(setup.visitors.in_machines(), 4);
}

/// As a copy does that was interrupted and is taken back.
async fn a_hold_can_be_repeated(setup: Setup) {
    for _ in 0..2 {
        setup.gate.hold_saves().await;
        setup.gate.hold_saves().await;
        setup.save(1).await;
        assert_eq!(setup.visitors.in_machines(), 0);
        setup.gate.let_saves_go();
        setup.gate.let_saves_go();
        setup.visitors.settle().await;
        assert_eq!(setup.visitors.in_machines(), 1);
        setup.is_done().await;
    }
}

async fn a_hold_that_was_given_up_still_holds(setup: Setup) {
    setup.save(1).await;
    {
        let mut holds = setup.gate.hold_saves();
        assert!(!is_done(&mut holds));
    }
    setup.save(1).await;
    assert_eq!(setup.visitors.in_machines(), 1);
    setup.is_done().await;
    assert_eq!(setup.visitors.in_machines(), 0);
    setup.gate.let_saves_go();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 1);
}

async fn opening_does_not_let_held_saves_go(setup: Setup) {
    setup.gate.hold_saves().await;
    setup.save(1).await;
    setup.gate.close().await;
    setup.gate.open();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 0, "the copy is not over");
    setup.gate.let_saves_go();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 1);
}

/// At a start, the copy is repaired before the switch.
async fn letting_saves_go_does_not_open_the_gate(setup: Setup) {
    setup.gate.close().await;
    setup.come(1).await;
    setup.save(1).await;
    setup.gate.hold_saves().await;
    setup.gate.let_saves_go();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 0, "the switch is not over");
    setup.gate.open();
    setup.visitors.settle().await;
    assert_eq!(setup.visitors.in_machines(), 2);
}
