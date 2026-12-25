//! What one choice would have cost for the same clicks.

use super::best::{self, Plan};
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
    /// The same seconds, each as often as its fork had slept by then: an awake fork still holds what its sleeps
    /// took on disk.
    pub sleep_seconds: u64,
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
        self.price(costs) / u128::from(costs.disk_per_memory.max(1)) / 1_000_000
    }

    /// The same before anything is divided, so that prices can be added up without a loss.
    pub fn price(&self, costs: &Costs) -> u128 {
        let per_memory = u128::from(costs.disk_per_memory.max(1));
        let held = |seconds: u64, bytes: u64| {
            (u128::from(seconds) * 1_000_000_000).saturating_mul(u128::from(bytes))
        };
        let on_disk = self.awake_seconds.saturating_add(self.asleep_seconds);
        held(self.awake_seconds, costs.memory_bytes)
            .saturating_mul(per_memory)
            .saturating_add(held(on_disk, costs.disk_bytes))
            .saturating_add(held(self.sleep_seconds, costs.sleep_bytes))
            .saturating_add(
                (self.waited(costs).as_nanos())
                    .saturating_mul(u128::from(costs.waiting_bytes))
                    .saturating_mul(per_memory),
            )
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
        plan: match choice {
            Choice::BestPossible => best::plan(clicks, &world.costs),
            Choice::AlwaysKeep | Choice::AlwaysDelete | Choice::Guesses | Choice::Rule => {
                Plan::new()
            }
        },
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
        replay.let_go(now, now.is_multiple_of(pass_every))?;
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
    sleeps: u32,
}

struct Replay<'a> {
    choice: Choice,
    world: &'a World,
    forks: BTreeMap<&'a str, Simulated>,
    bill: Bill,
    /// Only for `BestPossible`.
    plan: Plan<'a>,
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
            sleeps: 0,
        });
        fork.is_awake = true;
        fork.held_until = fork.held_until.max(visit.until);
        Ok(())
    }

    /// If no place is free, a fork falls asleep for it, or goes away. `false`: all of them are in use.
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
        let Some((who, fork)) = first.and_then(|who| Some((who, self.forks.get_mut(who)?))) else {
            return Ok(false);
        };
        if self.choice == Choice::Rule && !self.world.costs.is_worth_a_sleep(fork.sleeps) {
            self.forks.remove(who);
        } else {
            fork.fall_asleep();
        }
        Ok(true)
    }

    /// What the choice does with idle forks at the end of a second.
    fn let_go(&mut self, now: u64, is_pass: bool) -> Result<(), ReplayError> {
        let mut gone = Vec::new();
        for (who, fork) in &mut self.forks {
            if fork.held_until > now {
                continue;
            }
            let what = match self.choice {
                Choice::AlwaysKeep => Next::Keep,
                Choice::AlwaysDelete => Next::Remove,
                Choice::Guesses if is_pass => {
                    policy::next(&fork.for_the_rule(now)?, time(now)?, GUESSES)
                }
                Choice::Rule if is_pass => {
                    let fork = fork.for_the_rule(now)?;
                    policy::next(&fork, time(now)?, self.world.costs.times_of(&fork))
                }
                Choice::Guesses | Choice::Rule => Next::Keep,
                // It decides once for each pause, at its beginning.
                Choice::BestPossible => {
                    let planned = self.plan.get(&(*who, now));
                    planned.copied().unwrap_or(Next::Keep)
                }
            };
            match what {
                Next::Keep => {}
                Next::Sleep => fork.fall_asleep(),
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
            self.bill.sleep_seconds += seconds * u64::from(fork.sleeps);
            match fork.is_awake {
                true => self.bill.awake_seconds += seconds,
                false => self.bill.asleep_seconds += seconds,
            }
        }
    }
}

impl Simulated {
    fn fall_asleep(&mut self) {
        self.is_awake = false;
        self.sleeps += 1;
    }

    fn for_the_rule(&self, now: u64) -> Result<Fork, ReplayError> {
        Ok(Fork {
            is_awake: self.is_awake,
            open_leases: usize::from(self.held_until > now),
            last_used: time(self.held_until)?,
            sleeps: self.sleeps,
        })
    }
}

fn time(seconds: u64) -> Result<Time, ReplayError> {
    Time::from_seconds(seconds).map_err(|_| ReplayError::TooLate)
}
