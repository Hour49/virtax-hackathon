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
    /// What it takes on disk before it has ever slept.
    pub disk_bytes: u64,
    /// What each sleep adds to that. An estimate for a fork that writes little: a lot of writing makes it more, and
    /// virtax can give a part back while the fork is awake (spec 01). Removing the fork gives back everything.
    pub sleep_bytes: u64,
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
            disk_bytes: 64 << 20,
            sleep_bytes: 192 << 20,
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
    /// What a fork holds on disk that has slept so often, awake or asleep.
    pub fn stored(&self, sleeps: u32) -> u64 {
        let slept = self.sleep_bytes.saturating_mul(u64::from(sleeps));
        self.disk_bytes.saturating_add(slept)
    }

    /// May a fork that has slept so often sleep once more? If not, gone is cheaper than asleep before sleeping has
    /// paid off.
    pub fn is_worth_a_sleep(&self, sleeps: u32) -> bool {
        let times = self.times(sleeps);
        times.sleep_after < times.remove_after
    }

    pub fn times_of(&self, fork: &Fork) -> Times {
        if fork.is_awake {
            return self.times(fork.sleeps);
        }
        // Its row counts the sleep that it is in. One without any slept at least this once.
        let remove_after = self.asleep_for(fork.sleeps.max(1));
        Times {
            sleep_after: remove_after,
            remove_after,
        }
    }

    /// How long a fork is kept that sleeps for the so-manieth time, counted from its last use.
    fn asleep_for(&self, sleeps: u32) -> Duration {
        let price = self.price(self.start.saturating_sub(self.wake));
        until_it_costs(price, u128::from(self.stored(sleeps)))
    }

    /// Multiplied by `disk_per_memory` like everything here, so that nothing is divided before the end.
    fn price(&self, wait: Duration) -> u128 {
        wait.as_nanos()
            .saturating_mul(u128::from(self.waiting_bytes))
            .saturating_mul(self.per_memory())
    }

    fn per_memory(&self) -> u128 {
        u128::from(self.disk_per_memory.max(1))
    }

    /// For a fork that is awake and has slept so often. What its sleeps took on disk it holds awake as well.
    pub fn times(&self, sleeps: u32) -> Times {
        let awake = (u128::from(self.memory_bytes) * self.per_memory())
            .saturating_add(u128::from(self.stored(sleeps)));
        let once_more = sleeps.saturating_add(1);
        let asleep = u128::from(self.stored(once_more));
        let sleep_after = until_it_costs(self.price(self.wake), awake.saturating_sub(asleep));
        let remove_after = self.asleep_for(once_more);
        if sleep_after < remove_after {
            return Times {
                sleep_after,
                remove_after,
            };
        }
        // Gone is cheaper than asleep before sleeping has paid off.
        let remove_after = until_it_costs(self.price(self.start), awake);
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
        // At most (2^64 x 2^32 + 2^64) x 2^30, so this product fits.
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
    /// How often it was put to sleep, with the sleep that it is in.
    pub sleeps: u32,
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

/// Which forks may make room when it is short, and in which order: the one that was idle longest first. Each sleeps,
/// or goes away if it is not worth another sleep.
pub fn sleep_first<K: Ord>(forks: Vec<(K, Fork)>) -> Vec<K> {
    let mut idle: Vec<_> = forks
        .into_iter()
        .filter(|(_, fork)| fork.is_awake && fork.open_leases == 0)
        .map(|(key, fork)| (fork.last_used, key))
        .collect();
    idle.sort();
    idle.into_iter().map(|(_, key)| key).collect()
}
