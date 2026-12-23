//! The router's gate, without a router.

use crate::lock;
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use yours_core::ports::router::PageGate;

#[derive(Default)]
struct State {
    is_closed: bool,
    in_machines: usize,
    waiting: Vec<Waker>,
}

impl State {
    fn wake_all(&mut self) {
        for waker in self.waiting.drain(..) {
            waker.wake();
        }
    }
}

/// The fake of `PageGate`. It really waits: `close` is not done while a test keeps a page open.
#[derive(Clone, Default)]
pub struct FakeGate(Arc<Mutex<State>>);

/// A page that is in a machine, until it is dropped.
#[must_use = "the page is over as soon as this is dropped"]
pub struct OpenPage(FakeGate);

impl Drop for OpenPage {
    fn drop(&mut self) {
        let mut state = lock(&self.0.0);
        state.in_machines -= 1;
        state.wake_all();
    }
}

impl FakeGate {
    /// A page request. It waits while the gate is closed.
    pub async fn page(&self) -> OpenPage {
        self.when(|state| !state.is_closed, |state| state.in_machines += 1)
            .await;
        OpenPage(self.clone())
    }

    pub fn is_closed(&self) -> bool {
        lock(&self.0).is_closed
    }

    pub fn in_machines(&self) -> usize {
        lock(&self.0).in_machines
    }

    async fn when(&self, fits: impl Fn(&State) -> bool, act: impl Fn(&mut State)) {
        poll_fn(|context| {
            let mut state = lock(&self.0);
            if fits(&state) {
                act(&mut state);
                return Poll::Ready(());
            }
            state.waiting.push(context.waker().clone());
            Poll::Pending
        })
        .await;
    }
}

impl PageGate for FakeGate {
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            lock(&self.0).is_closed = true;
            self.when(|state| state.in_machines == 0, |_| {}).await;
        })
    }

    fn open(&self) {
        let mut state = lock(&self.0);
        state.is_closed = false;
        state.wake_all();
    }
}
