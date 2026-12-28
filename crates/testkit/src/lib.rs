//! A fake for every port, the test suites for the ports, and builders for test data.
//! README.md says how to use them.

pub mod answers;
mod app;
pub mod build;
pub mod club;
pub mod connections;
pub mod fault;
pub mod fleet;
pub mod gate;
pub mod guest;
pub mod kept_pages;
pub mod ledger;
pub mod live;
pub mod live_database;
pub mod model;
pub mod orders;
pub mod places;
pub mod platform;
pub mod school;
pub mod sharing;
pub mod suite;
pub mod system;
pub mod updates;

use std::future::Future;
use std::pin::pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread;

/// Runs a future to its end without a runtime. The fakes never wait, so this returns at once. A
/// future that waits for something else keeps this thread busy.
pub fn run<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        thread::yield_now();
    }
}

/// A test that failed while it held the lock says so itself. The others can go on.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
