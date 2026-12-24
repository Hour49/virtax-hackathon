//! Plays several people at once, in every order that the test allows. The test holds calls back with
//! `Turns`, and `in_every_order` decides which of them goes on next. Nothing depends on timing.
//!
//! It knows no runtime. The test says how to run a scene and how to wait until nobody can go on.
#![allow(clippy::panic, clippy::indexing_slicing)]

use crate::lock;
use std::future::poll_fn;
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};

/// All orders with up to so many differences are always played.
const FEWEST_DIFFERENCES: usize = 2;
/// Beyond that we stop after so many orders, also in the middle.
const ENOUGH: usize = 1500;

/// Somebody who waits for a turn. `None`: the turn has come.
type Place = Arc<Mutex<Option<Waker>>>;

#[derive(Default)]
struct Line {
    holds: bool,
    waiting: Vec<(String, Place)>,
}

/// Holds back whoever asks for a turn. Without `hold`, everybody goes on at once.
#[derive(Default)]
pub struct Turns(Mutex<Line>);

/// Leaves the line also when the one who waits is cancelled.
struct Leaves<'a>(&'a Turns, Place);

impl Drop for Leaves<'_> {
    fn drop(&mut self) {
        let mut line = lock(&self.0.0);
        line.waiting
            .retain(|(_, place)| !Arc::ptr_eq(place, &self.1));
    }
}

impl Turns {
    /// `false` lets everybody go.
    pub fn hold(&self, holds: bool) {
        let waiting = {
            let mut line = lock(&self.0);
            line.holds = holds;
            std::mem::take(&mut line.waiting)
        };
        for (_, place) in waiting {
            wake(&place);
        }
    }

    pub async fn turn(&self, name: impl Into<String>) {
        let place = Place::new(Mutex::new(Some(Waker::noop().clone())));
        {
            let mut line = lock(&self.0);
            if !line.holds {
                return;
            }
            line.waiting.push((name.into(), place.clone()));
        }
        let _leaves = Leaves(self, place.clone());
        poll_fn(|context| {
            let mut waker = lock(&place);
            if waker.is_none() {
                return Poll::Ready(());
            }
            *waker = Some(context.waker().clone());
            Poll::Pending
        })
        .await;
    }

    /// Who waits now, in the order in which they came.
    pub fn waiting(&self) -> Vec<String> {
        let line = lock(&self.0);
        line.waiting.iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn let_go(&self, number: usize) {
        let (_, place) = lock(&self.0).waiting.remove(number);
        wake(&place);
    }
}

fn wake(place: &Place) {
    if let Some(waker) = lock(place).take() {
        waker.wake();
    }
}

/// Which of those who wait goes next, each time that there was a choice.
#[derive(Default)]
pub struct Order {
    /// What was picked, and out of how many.
    picked: Vec<(usize, usize)>,
    next: usize,
    log: Vec<String>,
}

impl Order {
    /// Lets one after the other go, until `is_over`. `settle` returns when nobody can go on. It gets
    /// `true` when nobody waits for a turn either: then only time can help.
    pub async fn play(
        &mut self,
        turns: &Turns,
        is_over: impl Fn() -> bool,
        settle: impl AsyncFn(bool),
    ) {
        let mut waited = 0;
        loop {
            settle(false).await;
            if is_over() {
                return;
            }
            let waiting = turns.waiting();
            if waiting.is_empty() {
                waited += 1;
                assert!(waited < 200, "nobody goes on");
                settle(true).await;
            } else {
                turns.let_go(self.pick(&waiting));
            }
        }
    }

    pub fn log(&self) -> &[String] {
        &self.log
    }

    fn pick(&mut self, waiting: &[String]) -> usize {
        if self.next == self.picked.len() {
            self.picked.push((0, waiting.len()));
        }
        let (number, of) = self.picked[self.next];
        assert_eq!(of, waiting.len(), "the same order must play the same way");
        self.next += 1;
        self.log.push(waiting[number].clone());
        number
    }

    /// The next order with at most this many differences from "who waited longest goes first".
    /// `None`: there is none. The other answer says if there are more with more differences.
    fn after(mut self, most: usize) -> (Option<Self>, bool) {
        let mut is_cut = false;
        while let Some((number, of)) = self.picked.pop() {
            let before = self.picked.iter().filter(|(number, _)| *number > 0);
            if number + 1 < of {
                if before.count() < most {
                    self.picked.push((number + 1, of));
                    let mut next = Self::default();
                    next.picked = std::mem::take(&mut self.picked);
                    return (Some(next), is_cut);
                }
                is_cut = true;
            }
        }
        (None, is_cut)
    }
}

impl Drop for Order {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("in this order:\n  {}", self.log.join("\n  "));
        }
    }
}

/// Plays the scene again and again, each time in another order: first with one difference from "who
/// waited longest goes first", then with two, and so on. A scene has to begin from nothing.
pub fn in_every_order(scene: impl Fn(&mut Order)) {
    let mut played = 0;
    for most in 0.. {
        let mut is_cut = false;
        let mut next = Some(Order::default());
        while let Some(mut order) = next {
            if most > FEWEST_DIFFERENCES && played >= ENOUGH {
                eprintln!("{played} orders: all with up to {} differences", most - 1);
                return;
            }
            scene(&mut order);
            played += 1;
            let (after, more) = order.after(most);
            is_cut |= more;
            next = after;
        }
        if !is_cut {
            eprintln!("{played} orders: all there are");
            return;
        }
    }
}
