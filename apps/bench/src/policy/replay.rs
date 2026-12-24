//! What one choice would have cost for the same clicks.

use super::clicks::{Clicks, Visit};
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;
use yours_core::time::Time;
use yours_fleet::policy::{self, Costs, Fork, Next, Times, sleep_first};

const GUESSES: Times = Times {
    sleep_after: Duration::from_secs(10 * 60),
    remove_after: Duration::from_secs(24 * 60 * 60),
};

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

impl fmt::Display for Choice {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(match self {
            Self::AlwaysKeep => "always keep",
            Self::AlwaysDelete => "always delete",
            Self::Guesses => "the guesses from before",
            Self::Rule => "the rule",
            Self::BestPossible => "best possible",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct World {
    pub costs: Costs,
    /// How many forks may be awake at once.
    pub places: usize,
    /// `Tidying::EVERY`, in whole seconds: only then an idle fork sleeps or goes, unless its place is needed.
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
    #[error("a time after the year 9999")]
    TooLate,
}

impl Bill {
    /// How long all people waited together, longer than with a running fork.
    pub fn waited(&self, costs: &Costs) -> Duration {
        let times = |wait: Duration, visits: u64| {
            wait.saturating_mul(u32::try_from(visits).unwrap_or(u32::MAX))
        };
        times(costs.wake, self.woken).saturating_add(times(costs.start, self.started))
    }

    /// In bytes x milliseconds, as in spec 01. Somebody who was turned away is not in it.
    pub fn cost(&self, costs: &Costs) -> u128 {
        let held = |seconds: u64, bytes: u64| {
            (u128::from(seconds) * 1000).saturating_mul(u128::from(bytes))
        };
        let waited = self.waited(costs).as_nanos();
        held(self.awake_seconds, costs.memory_bytes)
            .saturating_add(
                held(self.asleep_seconds, costs.stored_bytes)
                    / u128::from(costs.disk_per_memory.max(1)),
            )
            .saturating_add(waited.saturating_mul(u128::from(costs.waiting_bytes)) / 1_000_000)
    }
}

pub fn replay(clicks: &Clicks, choice: Choice, world: &World) -> Result<Bill, ReplayError> {
    let pass_every = world.pass_every.as_secs();
    if world.places == 0 || pass_every == 0 {
        return Err(ReplayError::World);
    }
    let mut replay = Replay {
        choice,
        world,
        forks: BTreeMap::new(),
        bill: Bill::default(),
    };
    let mut visits = clicks.visits.as_slice();
    let mut now = 0;
    loop {
        while let Some((visit, later)) = visits.split_first()
            && visit.at <= now
        {
            replay.visit(visit, now)?;
            visits = later;
        }
        replay.let_go(now, now.is_multiple_of(pass_every), visits)?;
        if now >= clicks.ends {
            return Ok(replay.bill);
        }
        let next_pass = (now - now % pass_every).saturating_add(pass_every);
        let next_visit = visits.first().map(|visit| visit.at);
        let next_end = replay.forks.values().map(|fork| fork.held_until);
        let next = next_end
            .filter(|end| *end > now)
            .chain(next_visit)
            .fold(next_pass.min(clicks.ends), u64::min);
        replay.hold(next - now);
        now = next;
    }
}

struct Simulated {
    is_awake: bool,
    /// The end of its last lease, also one that is still open.
    held_until: u64,
}

struct Replay<'a> {
    choice: Choice,
    world: &'a World,
    forks: BTreeMap<&'a str, Simulated>,
    bill: Bill,
}

impl<'a> Replay<'a> {
    fn visit(&mut self, visit: &'a Visit, now: u64) -> Result<(), ReplayError> {
        let who = visit.who.as_str();
        let found = self.forks.get(who).map(|fork| fork.is_awake);
        if found != Some(true) {
            if !self.has_place(now)? {
                self.bill.turned_away += 1;
                return Ok(());
            }
            match found {
                Some(_) => self.bill.woken += 1,
                None => self.bill.started += 1,
            }
        }
        let fork = self.forks.entry(who).or_insert(Simulated {
            is_awake: true,
            held_until: visit.until,
        });
        fork.is_awake = true;
        fork.held_until = fork.held_until.max(visit.until);
        Ok(())
    }

    /// If no place is free, a fork falls asleep for it. `false`: all of them are in use.
    fn has_place(&mut self, now: u64) -> Result<bool, ReplayError> {
        let awake = self.forks.values().filter(|fork| fork.is_awake).count();
        if self.choice == Choice::BestPossible || awake < self.world.places {
            return Ok(true);
        }
        self.bill.was_full = true;
        let mut forks = Vec::new();
        for (who, fork) in &self.forks {
            forks.push((*who, fork.for_the_rule(now)?));
        }
        let first = sleep_first(forks).into_iter().next();
        match first.and_then(|who| self.forks.get_mut(who)) {
            Some(fork) => {
                fork.is_awake = false;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// What the choice does with idle forks at the end of a second. `later` are the visits that still come.
    fn let_go(&mut self, now: u64, is_pass: bool, later: &[Visit]) -> Result<(), ReplayError> {
        let times = match self.choice {
            Choice::Guesses => GUESSES,
            Choice::AlwaysKeep | Choice::AlwaysDelete | Choice::Rule | Choice::BestPossible => {
                self.world.costs.times()
            }
        };
        let mut gone = Vec::new();
        for (who, fork) in &mut self.forks {
            if fork.held_until > now {
                continue;
            }
            let what = match self.choice {
                Choice::AlwaysKeep => Next::Keep,
                Choice::AlwaysDelete => Next::Remove,
                Choice::Guesses | Choice::Rule if is_pass => {
                    policy::next(&fork.for_the_rule(now)?, time(now)?, times)
                }
                Choice::Guesses | Choice::Rule => Next::Keep,
                // It decides once for each pause, at its beginning.
                Choice::BestPossible if fork.held_until == now => {
                    let next = later.iter().find(|visit| visit.who == *who);
                    cheapest(next.map(|visit| visit.at - now), &self.world.costs)
                }
                Choice::BestPossible => Next::Keep,
            };
            match what {
                Next::Keep => {}
                Next::Sleep => fork.is_awake = false,
                Next::Remove => gone.push(*who),
            }
        }
        for who in gone {
            self.forks.remove(who);
        }
        Ok(())
    }

    fn hold(&mut self, seconds: u64) {
        for fork in self.forks.values() {
            match fork.is_awake {
                true => self.bill.awake_seconds += seconds,
                false => self.bill.asleep_seconds += seconds,
            }
        }
    }
}

impl Simulated {
    fn for_the_rule(&self, now: u64) -> Result<Fork, ReplayError> {
        Ok(Fork {
            is_awake: self.is_awake,
            open_leases: usize::from(self.held_until > now),
            last_used: time(self.held_until)?,
        })
    }
}

/// For a pause of which somebody knows how long it is. `None`: nobody comes back.
fn cheapest(pause: Option<u64>, costs: &Costs) -> Next {
    let Some(seconds) = pause else {
        return Next::Remove;
    };
    let awake = Bill {
        awake_seconds: seconds,
        ..Bill::default()
    };
    let asleep = Bill {
        asleep_seconds: seconds,
        woken: 1,
        ..Bill::default()
    };
    let gone = Bill {
        started: 1,
        ..Bill::default()
    };
    let (awake, asleep, gone) = (awake.cost(costs), asleep.cost(costs), gone.cost(costs));
    if awake <= asleep.min(gone) {
        Next::Keep
    } else if asleep <= gone {
        Next::Sleep
    } else {
        Next::Remove
    }
}

fn time(seconds: u64) -> Result<Time, ReplayError> {
    Time::from_seconds(seconds).map_err(|_| ReplayError::TooLate)
}
