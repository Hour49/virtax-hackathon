//! A clock that stands still, and IDs that can be guessed.

use crate::lock;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use yours_core::ports::system::{Clock, Ids};
use yours_core::time::Time;

/// It moves only when a test moves it.
pub struct FakeClock(Mutex<Time>);

impl FakeClock {
    pub fn new(now: Time) -> Self {
        Self(Mutex::new(now))
    }

    pub fn pass(&self, seconds: u64) {
        let mut now = lock(&self.0);
        *now = now.plus(seconds);
    }

    /// Also back in time, as a real clock can go.
    pub fn set(&self, now: Time) {
        *lock(&self.0) = now;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Time {
        *lock(&self.0)
    }
}

/// 1, 2, 3 and so on. Two tests that do the same get the same IDs.
#[derive(Default)]
pub struct FakeIds(AtomicU64);

impl Ids for FakeIds {
    fn random(&self) -> [u8; 16] {
        let number = self.0.fetch_add(1, Ordering::Relaxed) + 1;
        u128::from(number).to_be_bytes()
    }
}
