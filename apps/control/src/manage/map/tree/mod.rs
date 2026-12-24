//! The tree (spec 03, "The tree"): the whole life of the app, release by release. It is told from what the
//! ledger has stored, and nothing is asked or guessed here.
//!
//! `past` reads what the updates did, `way` names and draws each way, `place` puts the branches somewhere,
//! `picture` and `ends` draw them, `grow` lets them grow once, and `words` has everything around the picture.

mod ends;
mod grow;
mod past;
mod picture;
mod place;
#[cfg(test)]
mod tests;
mod way;
mod words;

use super::changed::Marks;
use super::meaning::{Kind, Map, Parent, Stage, Wish, how, is_test};
use super::read::Facts;
use past::{History, came};
use std::collections::BTreeMap;
use way::Way;
pub(super) use words::{NO_TREE, page};
use yours_core::ids::{FamilyId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord};
use yours_updates::plan::{Doubt, doubt};

const STYLE: &str = include_str!("style.css");

pub(super) fn style(grows: bool) -> &'static str {
    match grows {
        true => grow::STYLE_THAT_GROWS.as_str(),
        false => STYLE,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LevelState {
    Live,
    Past,
    /// It grows: the update to it is going on, and nobody is there yet.
    Next,
    /// The live database gives no answer.
    Unknown,
}

struct Level {
    name: String,
    state: LevelState,
}

struct Sign {
    /// Its level, from 0.
    at: usize,
    way: Way,
    /// How many tries of a done update did not pass.
    stopped: usize,
    /// On the level that grows: what a person has to decide, or has decided.
    doubt: Option<Doubt>,
    /// It has just come in.
    is_new: bool,
}

impl Sign {
    /// `is_next`: it is a test on a copy, and nobody has moved.
    fn says(&self, is_next: bool) -> String {
        self.way.says(is_next, self.doubt)
    }

    /// Its tests have shown that it works there. A yes to a check that proves nothing has not.
    fn is_shown_to_work(&self) -> bool {
        self.way.is_there() && !matches!(self.doubt, Some(Doubt::Check | Doubt::CheckAndPage))
    }
}

struct Branch<'a> {
    number: u32,
    parent: Option<u32>,
    /// `None`: we don't know it.
    people: Option<usize>,
    text: &'a str,
    /// The oldest first. There is always one.
    signs: Vec<Sign>,
    /// The leaves: the machines that people can use.
    machines: Vec<Kind>,
}

struct Tree<'a> {
    /// The oldest first. There is always one.
    levels: Vec<Level>,
    /// By number.
    branches: Vec<Branch<'a>>,
    /// How many use the normal app.
    people: Option<usize>,
    /// How many updates are done.
    updates: usize,
    /// The switch has begun, and the live database does not say whether it has happened.
    may_have_switched: bool,
}

impl Tree<'_> {
    fn is(&self, at: usize, state: LevelState) -> bool {
        self.levels
            .get(at)
            .is_some_and(|level| level.state == state)
    }

    fn named(&self, state: LevelState) -> Option<&str> {
        let level = self.levels.iter().find(|level| level.state == state);
        level.map(|level| level.name.as_str())
    }

    /// The place of the newest level.
    fn top(&self) -> usize {
        self.levels.len().saturating_sub(1)
    }

    /// The newest level that the normal app has reached.
    fn grown(&self) -> usize {
        let top = self.top();
        top.saturating_sub(usize::from(self.is(top, LevelState::Next)))
    }

    fn signs(&self) -> impl Iterator<Item = &Sign> {
        self.branches.iter().flat_map(|one| &one.signs)
    }

    /// How often this happened, in all updates that are done.
    fn count(&self, is_it: impl Fn(Way) -> bool) -> usize {
        let done = self.signs().filter(|sign| sign.at <= self.updates);
        done.filter(|sign| is_it(sign.way)).count()
    }
}

fn of<'a>(facts: &Facts, map: &Map<'a>, marks: &Marks) -> Tree<'a> {
    let done = facts.updates.iter();
    let done: Vec<_> = done.filter(|one| one.state == UpdateState::Done).collect();
    let next = map.update.filter(|_| map.has_next);
    let history = History::of(&facts.versions, &done);
    let mut families = BTreeMap::<&FamilyId, Vec<&VersionRecord>>::new();
    for row in &facts.versions {
        families.entry(&row.family).or_default().push(row);
    }
    let rings = Rings {
        facts,
        marks,
        levels: levels(facts, &done, next),
        updates: done.len(),
        next,
        history,
    };
    let shown = map.wishes.iter().filter(|wish| wish.stage != Stage::Ended);
    let branches = shown.map(|wish| {
        let rows = families.get(&wish.row.family);
        rings.branch(wish, rows.map(Vec::as_slice).unwrap_or_default())
    });
    Tree {
        branches: branches.collect(),
        people: people(facts, |version| *version == AppVersion::Main),
        updates: rings.updates,
        levels: rings.levels,
        may_have_switched: facts.live.is_none()
            && next.is_some_and(|update| update.state == UpdateState::Switching),
    }
}

/// Of the versions that fit, all together.
fn people(facts: &Facts, fits: impl Fn(&AppVersion) -> bool) -> Option<usize> {
    let all = facts.people.as_ref()?.iter();
    Some(all.filter(|(it, _)| fits(it)).map(|(_, many)| many).sum())
}

/// One for each update that is done, one for where the first of them began, and one for the update that is
/// going on.
fn levels(facts: &Facts, done: &[&UpdateRecord], next: Option<&UpdateRecord>) -> Vec<Level> {
    let first = match (done.first().copied(), next) {
        (Some(update), _) | (None, Some(update)) => Some(&update.from),
        (None, None) => {
            let mut builds = facts.versions.iter().filter_map(|row| row.build.as_ref());
            let live = facts.live.as_ref();
            live.or_else(|| builds.next().map(|build| &build.release))
        }
    };
    let first = first.map_or("unknown", |first| first.as_str());
    let past = done.iter().map(|update| update.to.as_str());
    let past = std::iter::once(first).chain(past).map(|name| (name, false));
    let all = past.chain(next.map(|update| (update.to.as_str(), true)));
    let live = facts.live.as_ref().map(|live| live.as_str());
    let state = |name, is_next| match live {
        // It switches a moment before the ledger hears of it.
        Some(live) if live == name => LevelState::Live,
        _ if is_next => LevelState::Next,
        Some(_) => LevelState::Past,
        None => LevelState::Unknown,
    };
    all.map(|(name, is_next)| Level {
        name: name.to_owned(),
        state: state(name, is_next),
    })
    .collect()
}

/// What all branches need.
struct Rings<'a> {
    facts: &'a Facts,
    marks: &'a Marks,
    levels: Vec<Level>,
    /// How many updates are done. It is also the place of the level that the last one of them made.
    updates: usize,
    next: Option<&'a UpdateRecord>,
    history: History<'a>,
}

impl Rings<'_> {
    /// `rows`: all of this wish, oldest first.
    fn branch<'a>(&self, wish: &Wish<'a>, rows: &[&VersionRecord]) -> Branch<'a> {
        let machines = wish.machines.iter().filter(|one| !is_test(one));
        Branch {
            number: wish.number,
            parent: match wish.parent {
                Parent::Wish(parent) => Some(parent),
                Parent::Main | Parent::Lost => None,
            },
            // Right after a switch some of them can still be on the old build.
            people: people(self.facts, |version| match version {
                AppVersion::Wish(id) => rows.iter().any(|row| row.id == *id),
                AppVersion::Main => false,
            }),
            text: wish.row.words.as_str(),
            signs: self.signs(wish, rows),
            machines: machines.filter_map(|one| Kind::of(one.state)).collect(),
        }
    }

    fn signs(&self, wish: &Wish<'_>, rows: &[&VersionRecord]) -> Vec<Sign> {
        let sign = |at, way| Sign {
            at,
            way,
            stopped: 0,
            doubt: None,
            is_new: false,
        };
        let live = self.levels.iter();
        let live = live
            .clone()
            .position(|level| level.state == LevelState::Live)
            .unwrap_or(self.updates);
        if wish.stage == Stage::Making {
            return vec![sign(live, Way::Making)];
        }
        let past = self.history.of_wish(rows);
        let builds = rows.iter().filter_map(|row| row.build.as_ref());
        let builds = builds.filter_map(|build| {
            let mut names = self.levels.iter().map(|level| level.name.as_str());
            names.position(|name| name == build.release.as_str())
        });
        let tested = past.ways.iter().position(Option::is_some);
        let made = builds.chain(tested).min().unwrap_or(live);
        let ways = (1..).zip(&past.ways).filter(|(at, _)| *at > made);
        let ways = ways.map(|(at, went)| {
            let (way, stopped) = went.unwrap_or((Way::Absent, 0));
            Sign {
                stopped,
                ..sign(at, way)
            }
        });
        let mut signs = vec![sign(made, Way::Made)];
        signs.extend(ways);
        let next = self.updates + 1;
        if let Some((way, doubt)) = self.next_way(wish, past.now).filter(|_| made < next) {
            signs.push(Sign {
                at: next,
                way,
                stopped: 0,
                doubt,
                is_new: self.marks.has_result(wish.number),
            });
        }
        signs
    }

    /// On the level that grows. `now`: the version that people use, if an update has tested the wish before.
    fn next_way(&self, wish: &Wish<'_>, now: Option<&VersionId>) -> Option<(Way, Option<Doubt>)> {
        let (update, known) = (self.next?, wish.next.as_ref()?);
        // The wish can have two rows: the old build that is kept for a twig is tested too.
        let now = now.unwrap_or(&wish.row.id);
        let mut results = self.facts.results.iter().flatten();
        let own = results
            .find(|one| one.version == *now)
            .map(|one| how(one, update));
        let row = update.versions.get(now);
        let way = Way::on_a_copy(own.unwrap_or(known.result), || came(row));
        Some((way, row.and_then(doubt)))
    }
}
