//! Calls to the outside wait here until nothing else can happen, and then the test chooses which one goes on.
//! So every order can be played, without a clock.

use std::future::poll_fn;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};

struct Waits<L> {
    number: usize,
    what: L,
    waker: Waker,
}

struct Queue<L> {
    /// The oldest first.
    waiting: Vec<Waits<L>>,
    /// How many came so far.
    came: usize,
    /// These may go on.
    called: Vec<usize>,
}

/// `L` says what waits.
pub struct Turnstile<L>(Mutex<Queue<L>>);

impl<L> Default for Turnstile<L> {
    fn default() -> Self {
        Self(Mutex::new(Queue {
            waiting: vec![],
            came: 0,
            called: vec![],
        }))
    }
}

/// Whoever is dropped while it waits does not wait any more.
struct Place<'a, L>(&'a Turnstile<L>, usize);

impl<L> Drop for Place<'_, L> {
    fn drop(&mut self) {
        let Self(turnstile, number) = self;
        let mut queue = turnstile.0.lock().unwrap();
        queue.waiting.retain(|one| one.number != *number);
    }
}

impl<L: Clone> Turnstile<L> {
    /// Comes back after `call`.
    pub async fn pass(&self, what: L) {
        let number = {
            let mut queue = self.0.lock().unwrap();
            queue.came += 1;
            queue.came
        };
        let _place = Place(self, number);
        poll_fn(|context| {
            let mut queue = self.0.lock().unwrap();
            if queue.called.contains(&number) {
                return Poll::Ready(());
            }
            queue.waiting.retain(|one| one.number != number);
            queue.waiting.push(Waits {
                number,
                what: what.clone(),
                waker: context.waker().clone(),
            });
            queue.waiting.sort_by_key(|one| one.number);
            Poll::Pending
        })
        .await;
    }

    /// Everything that waits now, the oldest first.
    pub fn waiting(&self) -> Vec<L> {
        let queue = self.0.lock().unwrap();
        queue.waiting.iter().map(|one| one.what.clone()).collect()
    }

    /// The one at this place of `waiting` goes on.
    pub fn call(&self, which: usize) {
        let mut queue = self.0.lock().unwrap();
        let one = queue.waiting.remove(which);
        queue.called.push(one.number);
        drop(queue);
        one.waker.wake();
    }
}

#[derive(Default)]
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Release);
    }
}

/// Runs a call to its end. Each time that nothing in it can go on by itself, `help` lets something happen that
/// it waits for. `None`: there was nothing to help with, so the program has ended in this call.
pub fn with_help<T>(call: impl Future<Output = T>, mut help: impl FnMut() -> bool) -> Option<T> {
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(woken.clone());
    let mut context = Context::from_waker(&waker);
    let mut call = pin!(call);
    for _ in 0..1_000_000 {
        woken.0.store(false, Ordering::Release);
        if let Poll::Ready(answer) = call.as_mut().poll(&mut context) {
            return Some(answer);
        }
        if !woken.0.load(Ordering::Acquire) && !help() {
            return None;
        }
    }
    panic!("it never comes to an end");
}
