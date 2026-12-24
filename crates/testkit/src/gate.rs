//! The router's gate, without a router.

use crate::lock;
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use yours_core::ports::router::PageGate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    View,
    Save,
}

/// The requests of one kind that are in a machine. When all of them are ended, a new round begins, and
/// a page of an older round doesn't count any more.
#[derive(Default)]
struct Running {
    round: usize,
    count: usize,
}

impl Running {
    fn end_all(&mut self) {
        self.round += 1;
        self.count = 0;
    }
}

#[derive(Default)]
struct State {
    is_closed: bool,
    holds_saves: bool,
    /// The short time of the running saves is over. Only while saves are held.
    hold_is_over: bool,
    views: Running,
    saves: Running,
    waiting: Vec<Waker>,
}

impl State {
    fn running(&mut self, kind: Kind) -> &mut Running {
        match kind {
            Kind::View => &mut self.views,
            Kind::Save => &mut self.saves,
        }
    }

    fn lets_in(&self, kind: Kind) -> bool {
        !self.is_closed && !(self.holds_saves && kind == Kind::Save)
    }

    fn wake_all(&mut self) {
        for waker in self.waiting.drain(..) {
            waker.wake();
        }
    }
}

/// The fake of `PageGate`. It really waits: `close` is not done while a test keeps a save open. It has
/// no clock, so the test says with `saves_take_too_long` when their time is over. The same goes for
/// `hold_saves` and `hold_takes_too_long`.
#[derive(Clone, Default)]
pub struct FakeGate(Arc<Mutex<State>>);

/// A request that is in a machine, until it is dropped or the gate ends it.
#[must_use = "the page is over as soon as this is dropped"]
pub struct OpenPage {
    gate: FakeGate,
    kind: Kind,
    round: usize,
}

impl OpenPage {
    /// The gate has ended it. A page view asks again with `FakeGate::page`, a save does not.
    pub fn was_ended(&self) -> bool {
        lock(&self.gate.0).running(self.kind).round != self.round
    }
}

impl Drop for OpenPage {
    fn drop(&mut self) {
        let mut state = lock(&self.gate.0);
        let running = state.running(self.kind);
        if running.round == self.round {
            running.count -= 1;
        }
        state.wake_all();
    }
}

impl FakeGate {
    /// A page view. It waits while the gate is closed.
    pub async fn page(&self) -> OpenPage {
        self.comes(Kind::View).await
    }

    /// A save. It waits while the gate is closed, and while saves are held.
    pub async fn save(&self) -> OpenPage {
        self.comes(Kind::Save).await
    }

    async fn comes(&self, kind: Kind) -> OpenPage {
        let enter = |state: &mut State| {
            let running = state.running(kind);
            running.count += 1;
            running.round
        };
        let round = self.when(|state| state.lets_in(kind), enter).await;
        OpenPage {
            gate: self.clone(),
            kind,
            round,
        }
    }

    /// The time for running saves is over. Nothing happens if the gate is open.
    pub fn saves_take_too_long(&self) {
        let mut state = lock(&self.0);
        if state.is_closed {
            state.saves.end_all();
            state.wake_all();
        }
    }

    /// The short time that a hold gives to running saves is over. They go on. Nothing happens if no
    /// save is held.
    pub fn hold_takes_too_long(&self) {
        let mut state = lock(&self.0);
        if state.holds_saves {
            state.hold_is_over = true;
            state.wake_all();
        }
    }

    pub fn holds_saves(&self) -> bool {
        lock(&self.0).holds_saves
    }

    pub fn is_closed(&self) -> bool {
        lock(&self.0).is_closed
    }

    pub fn in_machines(&self) -> usize {
        let state = lock(&self.0);
        state.views.count + state.saves.count
    }

    async fn when<T>(&self, fits: impl Fn(&State) -> bool, act: impl Fn(&mut State) -> T) -> T {
        poll_fn(|context| {
            let mut state = lock(&self.0);
            if fits(&state) {
                return Poll::Ready(act(&mut state));
            }
            state.waiting.push(context.waker().clone());
            Poll::Pending
        })
        .await
    }
}

impl PageGate for FakeGate {
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            {
                let mut state = lock(&self.0);
                state.is_closed = true;
                state.views.end_all();
            }
            self.when(|state| state.saves.count == 0, |_| {}).await;
        })
    }

    fn open(&self) {
        let mut state = lock(&self.0);
        state.is_closed = false;
        state.wake_all();
    }

    fn hold_saves(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            {
                let mut state = lock(&self.0);
                state.holds_saves = true;
                state.hold_is_over = false;
            }
            self.when(|state| state.saves.count == 0 || state.hold_is_over, |_| {})
                .await;
        })
    }

    fn let_saves_go(&self) {
        let mut state = lock(&self.0);
        state.holds_saves = false;
        state.hold_is_over = false;
        state.wake_all();
    }
}
