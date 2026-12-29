//! Comparing pages and data operations: noise and the four-way rule (spec 05, "Four-way check").
//!
//! `tests/compare/README.md` has the rules, and the tests for each. Here:
//! - `step` judges one step in all five worlds.
//! - `pages`, `styles` and `operations` turn what was recorded into lists that can be compared.
//! - `silences` finds the error pages that can be our own silence.
//! - `lists` finds out if the version makes the same difference as before. A wrong "same" would begin there.
//! - `became` says which of several changed items became which one, or that nobody knows.
//! - `columns` says the same about the columns of a table.
//! - `names` finds people whom only the version names.
//! - `unrecorded` finds what a page runs, loads or opens by itself.

mod became;
mod columns;
mod lists;
mod names;
mod operations;
mod pages;
mod silences;
mod step;
mod styles;
mod types;
mod unrecorded;

pub use types::*;

use operations::Renames;
use scraper::Selector;
use std::collections::{BTreeMap, BTreeSet};
use yours_core::formats::journey::JourneyId;

/// A pure function: no input or output, no clock, and it runs nothing.
///
/// If the wish and the release both change the largest pages that the limits let through, a step takes some
/// seconds. So call it where that blocks nobody.
pub fn compare(input: &CompareInput) -> Comparison {
    let named = silences::named(input);
    let input = named.as_ref().unwrap_or(input);
    let runs = [&input.a, &input.a2, &input.a_plus, &input.b, &input.b_plus];
    let worlds = runs.map(World::new);
    let lists = OwnLists::new(input, runs);
    let judged = input
        .steps
        .iter()
        .map(|key| (key.clone(), judge(key, &worlds, &lists)));
    let steps: BTreeMap<_, _> = judged.collect();
    let whole = whole_version(input, runs).into_iter().chain(lists.wrong());
    let whole = whole.map(|found| found.verdict(None, None));
    let overall = steps.values().cloned().chain(whole).max();
    let [.., version] = &worlds;
    let shown = input.steps.iter().filter_map(|key| version.step(key).ok());
    let shown = shown.filter(|step| step.page.is_ok());
    let opened: BTreeSet<_> = shown
        .filter_map(|step| step.address.split(['?', '#']).next())
        .collect();
    let unreached = input
        .known_pages
        .iter()
        .filter(|page| !opened.contains(page.as_str()));
    Comparison {
        unreached: unreached.cloned().collect(),
        overall: overall.unwrap_or(Verdict::Same),
        steps,
    }
}

/// What was found out about one thing, in the order of `Verdict`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    Look(Look),
    Gap(Gap),
    Fault(Fault),
}

impl Found {
    fn verdict(self, step: Option<&StepKey>, place: Option<String>) -> Verdict {
        let step = step.cloned();
        match self {
            Self::Look(kind) => Verdict::NeedsPerson(Reason { kind, step, place }),
            Self::Gap(kind) => Verdict::Unsure(Reason { kind, step, place }),
            Self::Fault(kind) => Verdict::Failed(Reason { kind, step, place }),
        }
    }
}

/// The worst that was found in a step. If several are as bad, it names the first of them.
fn judge(key: &StepKey, worlds: &[World; 5], lists: &OwnLists) -> Verdict {
    let findings = match worlds.each_ref().map(|world| world.step(key)) {
        [Ok(a), Ok(a2), Ok(a_plus), Ok(b), Ok(b_plus)] => {
            step::judge(key, [a, a2, a_plus, b, b_plus], lists)
        }
        // Whatever the other worlds show, the missing one could have shown it too.
        recorded => {
            let missing = recorded.into_iter().filter_map(Result::err).max();
            missing
                .map(|gap| (Found::Gap(gap), None))
                .into_iter()
                .collect()
        }
    };
    let worst = findings
        .into_iter()
        .reduce(|worst, next| if next.0 > worst.0 { next } else { worst });
    let worst = worst.map(|(found, place)| found.verdict(Some(key), place));
    let wrong = lists.wrong().map(|found| found.verdict(None, None));
    worst
        .into_iter()
        .chain(wrong)
        .max()
        .unwrap_or(Verdict::Same)
}

/// A recording without what comes after a silent step. Nobody knows what that step saved, so the rest of its
/// journey could differ for that reason alone.
struct World<'a> {
    run: &'a Run,
    /// The first silent step of each journey.
    silent: BTreeMap<&'a JourneyId, u16>,
}

impl<'a> World<'a> {
    fn new(run: &'a Run) -> Self {
        let mut silent = BTreeMap::new();
        for (key, step) in &run.steps {
            if matches!(step.page, Err(NoPage::NoAnswer)) {
                silent.entry(&key.journey).or_insert(key.step);
            }
        }
        Self { run, silent }
    }

    /// `Err`: why it is missing.
    fn step(&self, key: &StepKey) -> Result<&'a RecordedStep, Gap> {
        let silent = self.silent.get(&key.journey);
        let is_known = silent.is_none_or(|silent| key.step <= *silent);
        let step = self.run.steps.get(key).filter(|_| is_known);
        step.ok_or(state(self.run).unwrap_or(Gap::MissingStep))
    }
}

/// `None`: the run came to its end.
fn state(run: &Run) -> Option<Gap> {
    match run.state {
        RunState::Complete => None,
        RunState::CutOff => Some(Gap::CutOffRun),
        RunState::Full => Some(Gap::FullRun),
        RunState::Missing => Some(Gap::MissingRun),
    }
}

fn whole_version(input: &CompareInput, runs: [&Run; 5]) -> Vec<Found> {
    let check = match input.locked_check {
        LockedCheck::Passed => None,
        LockedCheck::Failed => Some(Found::Fault(Fault::CheckFailed)),
        LockedCheck::Unknown => Some(Found::Gap(Gap::CheckUnknown)),
    };
    let nothing = input.steps.is_empty().then_some(Gap::NothingToCompare);
    // Nobody planned these steps, so nobody would look at them.
    let mut recorded = runs.iter().flat_map(|run| run.steps.keys());
    let is_more = recorded.any(|key| !input.steps.contains(key));
    let more = is_more.then_some(Gap::MissingStep);
    let gaps = runs
        .into_iter()
        .filter_map(state)
        .chain(nothing)
        .chain(more);
    gaps.map(Found::Gap).chain(check).collect()
}

/// What we know ourselves about the app and its release. `None`: that list is wrong, so nothing is compared with
/// it, and no step counts as the same.
struct OwnLists<'a> {
    input: &'a CompareInput,
    /// The selector of each part, and its text.
    shared_parts: Option<Vec<(&'a str, Selector)>>,
    renames: Option<Renames<'a>>,
}

impl<'a> OwnLists<'a> {
    fn new(input: &'a CompareInput, runs: [&'a Run; 5]) -> Self {
        let selector = |text: &'a String| Some((text.as_str(), Selector::parse(text).ok()?));
        let steps = runs.into_iter().flat_map(|run| run.steps.values());
        let operations = steps.flat_map(|step| &step.operations);
        Self {
            input,
            shared_parts: input.shared_parts.iter().map(selector).collect(),
            renames: Renames::new(&input.renames, operations),
        }
    }

    fn wrong(&self) -> Option<Found> {
        let selector = self.shared_parts.is_none().then_some(Gap::BadSelector);
        let renames = self.renames.is_none().then_some(Gap::BadRenames);
        selector.or(renames).map(Found::Gap)
    }
}
