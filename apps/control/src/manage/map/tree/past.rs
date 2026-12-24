//! What the updates that are done did with each wish. The rules are those of the update itself
//! (`updates::plan`), so the tree can't tell another story than the switch.

use super::way::Way;
use std::collections::{BTreeMap, BTreeSet};
use yours_core::choice::why_not;
use yours_core::ids::{BuildHash, Hash, PersonId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::version::{
    Candidate, How, OldVersionSafety, TestedVersion, Try, UpdateRecord, VersionRecord,
    VersionResult,
};
use yours_updates::plan::{GoesTo, InUse, MOST_ROUNDS, Versions, decide, decision, rounds};

/// What one update did with one version.
struct Went {
    way: Way,
    /// How many tries did not pass.
    stopped: usize,
    /// What its people use from then on, if they stay with the wish.
    now: VersionId,
}

/// All updates that are done, the oldest first.
pub(super) struct History<'a>(Vec<BTreeMap<&'a VersionId, Went>>);

/// Of one wish.
pub(super) struct Past<'a> {
    /// One for each update. `None`: it was not part of it.
    pub ways: Vec<Option<(Way, usize)>>,
    /// The version that the last of them left. `None`: no update has tested the wish.
    pub now: Option<&'a VersionId>,
}

impl<'a> History<'a> {
    pub fn of(versions: &'a [VersionRecord], done: &[&'a UpdateRecord]) -> Self {
        let all = versions.iter().map(|row| (&row.id, row)).collect();
        let went = |update: &&'a UpdateRecord| {
            let rows = update.versions.iter();
            rows.map(|(id, row)| (id, went(update, &all, id, row)))
                .collect()
        };
        Self(done.iter().map(went).collect())
    }

    /// `rows`: all of the wish, oldest first.
    ///
    /// A wish can have two rows in one update: if a twig stays behind, the old build of its parent is kept
    /// for it, and the next update carries both over. So we follow the wish from build to build.
    pub fn of_wish(&self, rows: &[&VersionRecord]) -> Past<'_> {
        let mut past = Past {
            ways: vec![],
            now: None,
        };
        for update in &self.0 {
            let mut its = rows.iter().filter_map(|row| update.get(&row.id));
            let went = match past.now {
                None => its.next(),
                // If it was not there itself, the newest is what the wish is now.
                Some(now) => update.get(now).or_else(|| its.next_back()),
            };
            past.ways.push(went.map(|went| (went.way, went.stopped)));
            past.now = went.map(|went| &went.now).or(past.now);
        }
        past
    }
}

fn went(
    update: &UpdateRecord,
    versions: &BTreeMap<&VersionId, &VersionRecord>,
    id: &VersionId,
    row: &TestedVersion,
) -> Went {
    let goes_to = match Versions::new(in_use(update, versions, id)) {
        Ok(versions) => decision(update, &versions, id).goes_to,
        Err(error) => {
            // A damaged ledger. Nothing shows that it passed.
            tracing::warn!(%error, "the tree can't tell how a version came through an update");
            let safety = row.old_version.as_ref().map(|test| test.safety);
            let safety = safety.unwrap_or(OldVersionSafety::Unsafe);
            decide(VersionResult::Unsure, safety, false).goes_to
        }
    };
    let new = match row.tries.as_ref().map(|tries| &tries.last) {
        Some(Try::Built(new)) => Some(&new.version),
        Some(Try::Running | Try::NotUsable) | None => None,
    };
    let (way, now) = match goes_to {
        GoesTo::NewVersion => (came(Some(row)), new.unwrap_or(id)),
        GoesTo::OldVersion => (Way::Old(why_not(Some(row))), id),
        GoesTo::MainApp => (Way::Main(why_not(Some(row))), id),
    };
    // Whoever comes along has passed the last try. A failure of it can still be stored: the owner said no first, or
    // somebody whose records were not found has left the version since.
    let passed = match goes_to {
        GoesTo::NewVersion => row.tries.as_ref().map(|tries| tries.number),
        GoesTo::OldVersion | GoesTo::MainApp => None,
    };
    let failed = row.failures.keys();
    Went {
        way,
        stopped: failed.filter(|number| Some(**number) != passed).count(),
        now: now.clone(),
    }
}

/// This version and all that it is built on, as they were in this update. The ledger has forgotten the builds
/// of old versions, so the people and the build are those of the row. A parent without a row has an empty entry:
/// the update knows no result of it.
fn in_use(
    update: &UpdateRecord,
    versions: &BTreeMap<&VersionId, &VersionRecord>,
    id: &VersionId,
) -> BTreeMap<VersionId, InUse> {
    let mut all = BTreeMap::new();
    let mut open = Some(id);
    while let Some(id) = open.filter(|id| !all.contains_key(*id)) {
        let row = update.versions.get(id);
        let version = versions.get(id);
        let parent = row.and(version).map(|version| &version.parent);
        let tested = row.and_then(|row| row.old_version.as_ref());
        let new = row.and_then(|row| match &row.tries.as_ref()?.last {
            Try::Built(new) => Some(new),
            Try::Running | Try::NotUsable => None,
        });
        let author = version.map(|version| &version.author);
        let people = new.map(|new| who_counted(update, id, author, new));
        let it = InUse {
            parent: parent.cloned().unwrap_or(AppVersion::Main),
            // Without a test of the old build, the build says nothing.
            build: tested.map_or_else(|| BuildHash(Hash::of(b"")), |test| test.build.clone()),
            people: people.unwrap_or_default(),
        };
        all.insert(id.clone(), it);
        open = match parent {
            Some(AppVersion::Wish(parent)) => Some(parent),
            Some(AppVersion::Main) | None => None,
        };
    }
    all
}

/// Whose records had to be found before anybody could go to the new version: those of the people who used the old
/// one when the switch began, and of its author, if they are still in the school. Whoever has no answer has to be
/// in here, or a version would count as passed that nobody could go to.
fn who_counted(
    update: &UpdateRecord,
    id: &VersionId,
    author: Option<&PersonId>,
    new: &Candidate,
) -> BTreeSet<PersonId> {
    let mut all: BTreeSet<_> = match update.used_before.is_empty() {
        // Nobody used a version, or the row is from before this was stored.
        true => new.records_of.keys().cloned().collect(),
        false => {
            let used = update.used_before.iter();
            let used = used.filter(|(_, before)| before.version == *id);
            used.map(|(person, _)| person.clone()).collect()
        }
    };
    // The ledger doesn't say who is in the school. Without an answer they were, if the update has tried it as
    // often as it may.
    let is_there = |author: &&PersonId| {
        new.records_of.contains_key(*author) || rounds(update, id, &new.build) >= MOST_ROUNDS
    };
    all.extend(author.filter(is_there).cloned());
    all
}

/// How a version came along that did. Only the row knows it.
pub(super) fn came(row: Option<&TestedVersion>) -> Way {
    let Some(tries) = row.and_then(|row| row.tries.as_ref()) else {
        return Way::Along;
    };
    let how = match &tries.last {
        Try::Built(new) => new.how,
        Try::Running | Try::NotUsable => None,
    };
    match how {
        Some(How::CarriedOver) => Way::Itself,
        Some(How::Rebuilt) => Way::Ai(tries.number),
        // The second and the third try always ask the AI.
        None if tries.number > 1 => Way::Ai(tries.number),
        None => Way::Along,
    }
}
