//! What has just changed, so that it can move once. Only in memory: after a restart nothing is marked.

use super::meaning::{Map, Outcome};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{MachineId, ReleaseId};
use yours_core::machine::MachineState;
use yours_core::time::Time;

/// In seconds. As long as the page stays, so that each viewer gets a mark about once.
const LASTS: u64 = 3;
/// If nobody looked for so many seconds, we don't know when something happened.
const FORGETS: u64 = 30;

/// What the last map showed. What a look can't read stays as it was.
#[derive(Default)]
pub(super) struct Memory {
    last: Option<Seen>,
}

struct Seen {
    at: Time,
    live: Option<ReleaseId>,
    machines: BTreeMap<MachineId, MachineState>,
    /// By the number of the wish.
    results: BTreeMap<u32, Outcome>,
    /// When we saw the change.
    marks: BTreeMap<Mark, Time>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Mark {
    /// A machine of this wish woke up.
    Woke(u32),
    /// This wish has a result in the update.
    Result(u32),
    Switch,
}

/// What is marked on one page.
#[derive(Default)]
pub(super) struct Marks(BTreeSet<Mark>);

impl Marks {
    pub fn woke(&self, wish: u32) -> bool {
        self.0.contains(&Mark::Woke(wish))
    }

    pub fn has_result(&self, wish: u32) -> bool {
        self.0.contains(&Mark::Result(wish))
    }

    pub fn has_switched(&self) -> bool {
        self.0.contains(&Mark::Switch)
    }
}

impl Memory {
    pub fn look(&mut self, map: &Map<'_>, now: Time) -> Marks {
        let known = self
            .last
            .take()
            .filter(|last| now.since(last.at) <= FORGETS);
        let mut seen = Seen {
            at: now,
            live: map.live.cloned(),
            machines: machines(map).collect(),
            results: results(map).collect(),
            marks: BTreeMap::new(),
        };
        if let Some(known) = known {
            seen.marks = known.marks.clone();
            seen.marks.retain(|_, since| now.since(*since) < LASTS);
            seen.marks
                .extend(changes(&known, map).map(|mark| (mark, now)));
            seen.live = seen.live.or(known.live);
            if !map.knows_results {
                seen.results = known.results;
            }
        }
        let marks = Marks(seen.marks.keys().copied().collect());
        self.last = Some(seen);
        marks
    }
}

fn machines(map: &Map<'_>) -> impl Iterator<Item = (MachineId, MachineState)> {
    let all = map.wishes.iter().flat_map(|wish| &wish.machines);
    all.map(|machine| (machine.id.clone(), machine.state))
}

fn results(map: &Map<'_>) -> impl Iterator<Item = (u32, Outcome)> {
    let wishes = map.wishes.iter();
    wishes.filter_map(|wish| Some((wish.number, wish.next.as_ref()?.result)))
}

fn changes(known: &Seen, map: &Map<'_>) -> impl Iterator<Item = Mark> {
    let woke = map.wishes.iter().filter(|wish| {
        wish.machines.iter().any(|one| {
            let is_waking = match one.state {
                MachineState::Starting | MachineState::Waking | MachineState::Running => true,
                MachineState::Draining
                | MachineState::Sleeping
                | MachineState::Retiring
                | MachineState::Gone
                | MachineState::Unknown => false,
            };
            is_waking && known.machines.get(&one.id) != Some(&one.state)
        })
    });
    let ended = results(map).filter(|(wish, result)| {
        let is_known = match result {
            Outcome::Waits | Outcome::Tested | Outcome::TestedAgain => false,
            Outcome::Passed
            | Outcome::Differs
            | Outcome::Failed
            | Outcome::LeftBehind
            | Outcome::ParentFailed
            | Outcome::Unsure => true,
        };
        is_known
            && known
                .results
                .get(wish)
                .is_some_and(|before| before != result)
    });
    let has_switched = match (&known.live, map.live) {
        (Some(before), Some(live)) => before != live,
        _ => false,
    };
    let woke = woke.map(|wish| Mark::Woke(wish.number));
    let ended = ended.map(|(wish, _)| Mark::Result(wish));
    woke.chain(ended)
        .chain(has_switched.then_some(Mark::Switch))
}
