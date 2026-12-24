//! The suite for `PageGate`. A gate that closes too early lets a page save while an update changes
//! the database, and one that forgets somebody keeps them waiting.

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

/// People who open pages.
pub trait Visitors: Send + Sync {
    /// One more page request. Its page stays in the machine until `one_is_done`.
    fn one_comes(&self);
    fn in_machines(&self) -> usize;
    /// One page in a machine gets its answer.
    fn one_is_done(&self);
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
        closing_waits_for_every_page
        a_closed_gate_holds_pages_until_it_opens
        closing_and_opening_can_be_repeated
        a_closing_that_was_given_up_leaves_the_gate_closed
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

    async fn is_done(&self) {
        self.visitors.one_is_done();
        self.visitors.settle().await;
    }
}

async fn closing_waits_for_every_page(setup: Setup) {
    setup.come(2).await;
    assert_eq!(setup.visitors.in_machines(), 2);
    let mut closes = setup.gate.close();
    assert!(!is_done(&mut closes));
    // Somebody who comes now does not make it longer.
    setup.come(1).await;
    assert_eq!(setup.visitors.in_machines(), 2);
    setup.is_done().await;
    assert!(!is_done(&mut closes), "one page is still in a machine");
    setup.is_done().await;
    assert!(is_done(&mut closes));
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
    setup.come(1).await;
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
