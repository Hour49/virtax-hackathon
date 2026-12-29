//! What somebody would do with one fork who knows when its person comes back.
//!
//! Each sleep makes everything after it dearer, so the best for one pause is not always the best for the day.
//! That is why all pauses of a person are looked at together, from the last one back to the first.

use super::clicks::Clicks;
use super::replay::Bill;
use std::collections::BTreeMap;
use yours_fleet::policy::{Costs, Next};

/// What to do at the beginning of a pause: whose, and the second in which it begins.
pub type Plan<'a> = BTreeMap<(&'a str, u64), Next>;

/// From the beginning of a visit to the end of what kept the fork awake. Nobody chooses anything in between.
struct Busy {
    begins: u64,
    ends: u64,
}

pub fn plan<'a>(clicks: &'a Clicks, costs: &Costs) -> Plan<'a> {
    let mut people: BTreeMap<&str, Vec<Busy>> = BTreeMap::new();
    for visit in &clicks.visits {
        let all = people.entry(visit.who.as_str()).or_default();
        match all.last_mut() {
            Some(busy) if visit.at <= busy.ends => busy.ends = busy.ends.max(visit.until),
            _ => all.push(Busy {
                begins: visit.at,
                ends: visit.until,
            }),
        }
    }
    let mut plan = Plan::new();
    for (who, all) in people {
        for (busy, next) in all.iter().zip(for_one(&all, costs)) {
            plan.insert((who, busy.ends), next);
        }
    }
    plan
}

/// One answer for the pause after each time that it was busy.
fn for_one(all: &[Busy], costs: &Costs) -> Vec<Next> {
    // For each number of sleeps before it: what everything costs from here to the end, and what to do first. Nobody
    // comes back after the last one.
    let mut answers: Vec<Vec<(u128, Next)>> = vec![vec![(0, Next::Remove); all.len() + 1]];
    for pair in all.windows(2).rev() {
        let [before, after] = pair else { continue };
        let pause = after.begins - before.ends;
        let later = answers.last().map_or(&[][..], Vec::as_slice);
        // What it costs to come out of the pause with so many sleeps, to the end.
        let from = |sleeps: usize, bill: Bill| {
            let busy = held(after.ends - after.begins, 0, sleeps);
            let rest = later.get(sleeps).map(|(cost, _)| *cost);
            Some(bill.price(costs) + busy.price(costs) + rest?)
        };
        let gone = Bill {
            started: 1,
            ..Bill::default()
        };
        let answer = |sleeps: usize| {
            let asleep = Bill {
                woken: 1,
                ..held(0, pause, sleeps + 1)
            };
            let choices = [
                (from(sleeps, held(pause, 0, sleeps)), Next::Keep),
                (from(sleeps + 1, asleep), Next::Sleep),
                (from(0, gone), Next::Remove),
            ];
            // With the same cost the first one counts.
            let choices = choices
                .into_iter()
                .filter_map(|(cost, next)| Some((cost?, next)));
            choices.min_by_key(|(cost, _)| *cost)
        };
        let row = (0..later.len().saturating_sub(1))
            .filter_map(answer)
            .collect();
        answers.push(row);
    }
    // Now forwards, with the sleeps that there really are.
    let mut sleeps = 0;
    let mut plan = Vec::new();
    for row in answers.iter().rev() {
        let next = row.get(sleeps).map_or(Next::Remove, |(_, next)| *next);
        sleeps = match next {
            Next::Keep => sleeps,
            Next::Sleep => sleeps + 1,
            Next::Remove => 0,
        };
        plan.push(next);
    }
    plan
}

fn held(awake_seconds: u64, asleep_seconds: u64, sleeps: usize) -> Bill {
    let seconds = awake_seconds + asleep_seconds;
    Bill {
        awake_seconds,
        asleep_seconds,
        sleep_seconds: seconds * sleeps as u64,
        ..Bill::default()
    }
}
