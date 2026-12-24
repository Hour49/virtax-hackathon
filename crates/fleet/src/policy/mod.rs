//! Smart forks: when an idle fork stays awake, sleeps or is removed (spec 01, "Smart forks").
//!
//! Only cost is decided here, never safety: who may use which fork, and what must be retired, is decided
//! elsewhere. Nothing in here reads a clock or asks the platform.

#[cfg(test)]
mod tests;

use std::time::Duration;
use yours_core::time::Time;

/// What holding a fork and bringing it back costs. The same for every fork, because virtax doesn't say how
/// much memory one machine has used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Costs {
    /// What one idle fork takes of the server's memory while it is awake, without what it shares.
    pub memory_bytes: u64,
    /// What it takes on disk while it sleeps.
    pub stored_bytes: u64,
    /// So many bytes on disk cost as much as one byte of memory. At least 1.
    pub disk_per_memory: u32,
    /// How much longer than with a running fork somebody waits whose fork sleeps.
    pub wake: Duration,
    /// The same for somebody who has no fork any more.
    pub start: Duration,
    /// Letting a person wait for one second costs as much as keeping so many bytes of memory for one second.
    pub waiting_bytes: u64,
}

impl Default for Costs {
    /// Spec 01 says where each number comes from, and which ones are guesses.
    fn default() -> Self {
        Self {
            memory_bytes: 22 << 20,
            stored_bytes: 256 << 20,
            disk_per_memory: 50,
            wake: Duration::from_millis(112),
            start: Duration::from_millis(294),
            waiting_bytes: 60 << 30,
        }
    }
}

/// How long a fork may be idle, counted from its last use both times. In whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times {
    pub sleep_after: Duration,
    /// Never less than `sleep_after`. If both are the same, sleeping is not worth it.
    pub remove_after: Duration,
}

impl Costs {
    pub fn times(&self) -> Times {
        // Everything is multiplied by `disk_per_memory`, so that nothing is divided before the end.
        let per_memory = u128::from(self.disk_per_memory.max(1));
        let awake = u128::from(self.memory_bytes) * per_memory;
        let asleep = u128::from(self.stored_bytes);
        let price = |wait: Duration| {
            wait.as_nanos()
                .saturating_mul(u128::from(self.waiting_bytes))
                .saturating_mul(per_memory)
        };
        let (wake, start) = (price(self.wake), price(self.start));
        let sleep_after = until_it_costs(wake, awake.saturating_sub(asleep));
        let remove_after = until_it_costs(start.saturating_sub(wake), asleep);
        if sleep_after < remove_after {
            return Times {
                sleep_after,
                remove_after,
            };
        }
        // Gone is cheaper than asleep before sleeping has paid off.
        let remove_after = until_it_costs(start, awake);
        Times {
            sleep_after: remove_after,
            remove_after,
        }
    }
}

/// How long until holding something has cost `price`, in whole seconds and rounded up. What costs nothing to hold is
/// held for ever.
fn until_it_costs(price: u128, for_each_nanosecond: u128) -> Duration {
    const SECOND: u128 = 1_000_000_000;
    let seconds = match (price, for_each_nanosecond) {
        (0, _) => 0,
        (_, 0) => u128::MAX,
        // At most 2^64 x 2^32 x 2^30, so this product fits.
        (price, each) => price.div_ceil(each * SECOND),
    };
    Duration::from_secs(u64::try_from(seconds).unwrap_or(u64::MAX))
}

/// What the rule has to know about one private fork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fork {
    pub is_awake: bool,
    /// Whatever must keep a fork awake is a lease.
    pub open_leases: usize,
    /// When the last lease was given back.
    pub last_used: Time,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Keep,
    Sleep,
    Remove,
}

/// What happens to a fork now. Whoever asks does it, and asks again at the next pass.
pub fn next(fork: &Fork, now: Time, times: Times) -> Next {
    let idle = Duration::from_secs(now.since(fork.last_used));
    if fork.open_leases > 0 {
        Next::Keep
    } else if idle >= times.remove_after {
        Next::Remove
    } else if fork.is_awake && idle >= times.sleep_after {
        Next::Sleep
    } else {
        Next::Keep
    }
}

/// Which forks may be put to sleep when room is short, and in which order: the one that was idle longest first.
pub fn sleep_first<K: Ord>(forks: Vec<(K, Fork)>) -> Vec<K> {
    let mut idle: Vec<_> = forks
        .into_iter()
        .filter(|(_, fork)| fork.is_awake && fork.open_leases == 0)
        .map(|(key, fork)| (fork.last_used, key))
        .collect();
    idle.sort();
    idle.into_iter().map(|(_, key)| key).collect()
}
