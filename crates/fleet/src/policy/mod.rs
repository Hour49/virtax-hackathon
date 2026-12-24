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
    /// Not built yet (#52): these are the guesses that the rule replaces.
    pub fn times(&self) -> Times {
        Times {
            sleep_after: Duration::from_secs(600),
            remove_after: Duration::from_secs(86_400),
        }
    }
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

/// Not built yet (#52).
pub fn next(_fork: &Fork, _now: Time, _times: Times) -> Next {
    Next::Keep
}

/// Which forks may be put to sleep when room is short, and in which order: the one that was idle longest first.
///
/// Not built yet (#52).
pub fn sleep_first<K: Ord>(_forks: Vec<(K, Fork)>) -> Vec<K> {
    Vec::new()
}
