//! What one choice would have cost for the same clicks.

use super::clicks::Clicks;
use std::time::Duration;
use yours_fleet::policy::Costs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Choice {
    /// Awake for ever, unless somebody else needs the place.
    AlwaysKeep,
    /// Gone as soon as nothing keeps it awake.
    AlwaysDelete,
    /// Asleep after 10 minutes, gone after 24 hours: what the fleet did before the rule.
    Guesses,
    /// `yours_fleet::policy`, asked as often as the regular work asks it.
    Rule,
    /// Knows when everybody comes back, and has room for everybody. No real choice can do better.
    BestPossible,
}

impl Choice {
    pub const ALL: [Self; 5] = [
        Self::AlwaysKeep,
        Self::AlwaysDelete,
        Self::Guesses,
        Self::Rule,
        Self::BestPossible,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct World {
    pub costs: Costs,
    /// How many forks may be awake at once.
    pub places: usize,
    /// `Tidying::EVERY`: only then an idle fork sleeps or goes, unless its place is needed.
    pub pass_every: Duration,
}

/// Only counts, so that nobody has to believe our prices.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bill {
    /// The seconds of all forks together.
    pub awake_seconds: u64,
    pub asleep_seconds: u64,
    /// Visits that found their fork asleep.
    pub woken: u64,
    /// Visits that found no fork, also the first one of each person.
    pub started: u64,
    /// Visits that found all places held by leases.
    pub turned_away: u64,
    /// Was a place needed that was not free?
    pub was_full: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReplayError {
    #[error("no fork may be awake, or the regular work never comes")]
    World,
    #[error("the replay is not built yet (#52)")]
    NotBuilt,
}

impl Bill {
    /// How long all people waited together, longer than with a running fork. Not built yet (#52).
    pub fn waited(&self, _costs: &Costs) -> Duration {
        Duration::ZERO
    }

    /// In bytes x milliseconds, as in spec 01. Not built yet (#52).
    pub fn cost(&self, _costs: &Costs) -> u128 {
        0
    }
}

pub fn replay(_clicks: &Clicks, _choice: Choice, _world: &World) -> Result<Bill, ReplayError> {
    Err(ReplayError::NotBuilt)
}
