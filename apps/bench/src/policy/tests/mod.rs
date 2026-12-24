//! Small files worked out by hand, and the three invented patterns.

mod by_hand;
mod files;
mod patterns;

use super::clicks::{Clicks, Origin, Visit};
use super::{Bill, Choice, World, replay};
use std::time::Duration;
use yours_fleet::policy::Costs;

/// Not the default of the product, so that a new measurement changes no test. The rule gets 379 and 2,184
/// seconds from these costs, and less for a fork that has slept before (spec 01, "What the numbers give").
fn costs() -> Costs {
    Costs {
        memory_bytes: 22 << 20,
        disk_bytes: 64 << 20,
        sleep_bytes: 192 << 20,
        disk_per_memory: 50,
        wake: Duration::from_millis(112),
        start: Duration::from_millis(294),
        waiting_bytes: 60 << 30,
    }
}

fn world(places: usize) -> World {
    World {
        costs: costs(),
        places,
        pass_every: Duration::from_secs(60),
    }
}

/// `(at, until, who)`
fn clicks(ends: u64, visits: &[(u64, u64, &str)]) -> Clicks {
    let visits = visits.iter().map(|&(at, until, who)| Visit {
        at,
        until,
        who: who.to_owned(),
    });
    Clicks {
        origin: Origin::Invented,
        about: "a test".to_owned(),
        ends,
        visits: visits.collect(),
    }
}

/// Seconds awake, seconds asleep, woken, started. Nobody is turned away and room is not short. No fork that slept
/// is woken, or it is gone or the file ends in the same second. If one goes on, see `Bill::with_sleeps`.
fn bill(awake_seconds: u64, asleep_seconds: u64, woken: u64, started: u64) -> Bill {
    Bill {
        awake_seconds,
        asleep_seconds,
        sleep_seconds: asleep_seconds,
        woken,
        started,
        turned_away: 0,
        was_full: false,
    }
}

impl Bill {
    fn with_sleeps(self, sleep_seconds: u64) -> Self {
        Self {
            sleep_seconds,
            ..self
        }
    }
}

fn check(clicks: &Clicks, world: &World, expected: [(Choice, Bill); 5]) {
    for (choice, bill) in expected {
        assert_eq!(replay(clicks, choice, world), Ok(bill), "{choice:?}");
    }
}
