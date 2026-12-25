//! Are two wishes the same? (spec 06)

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{FamilyId, PersonId, ReleaseId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::sharing::{NamedWish, Outcome};
use yours_core::version::{Sharing, VersionRecord, WishState};

/// Every one more is run against all the others (starting value).
pub const MOST_WISHES: usize = 6;
/// How often each version is run against each check, each time in a fresh world.
pub const ROUNDS: u8 = 2;

/// Why these wishes can't be compared.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotNamed {
    #[error("only the owner of the app can do this")]
    NotAnOwner,
    #[error("name at least two wishes of two people")]
    TooFew,
    #[error("name at most {MOST_WISHES} wishes")]
    TooMany,
    #[error("{0} is named twice")]
    Twice(VersionId),
    /// Its author has not said yes to it, or it has no build, or it can't start.
    #[error("{0} is not in use")]
    NotUsable(VersionId),
    /// There are two levels only: shared, then personal.
    #[error("{0} is built on another wish")]
    BuiltOnAWish(VersionId),
    #[error("{0} is made for another release")]
    OtherRelease(VersionId),
    #[error("{0} is on its way to being shared already")]
    AlreadyOnItsWay(VersionId),
}

/// The owner says by hand that these wishes are alike. The order is theirs: if several versions could serve
/// everybody, the first one is picked. The owner may name their own wish too, because this approves nothing.
///
/// The first thing that is wrong is the answer: the owner, the number of wishes, one that is named twice, then
/// each wish in the order of `NotNamed`, and last the number of people.
pub fn name_wishes(
    by: &PersonId,
    owners: &[PersonId],
    wishes: &[VersionRecord],
    live: &ReleaseId,
) -> Result<Vec<NamedWish>, NotNamed> {
    if !owners.contains(by) {
        return Err(NotNamed::NotAnOwner);
    }
    if wishes.len() < 2 {
        return Err(NotNamed::TooFew);
    }
    if wishes.len() > MOST_WISHES {
        return Err(NotNamed::TooMany);
    }
    let mut seen = BTreeSet::new();
    if let Some(again) = wishes.iter().find(|row| !seen.insert(&row.id)) {
        return Err(NotNamed::Twice(again.id.clone()));
    }
    let named: Vec<_> = wishes
        .iter()
        .map(|row| name(row, live))
        .collect::<Result<_, _>>()?;
    let people: BTreeSet<_> = named.iter().map(|wish| &wish.author).collect();
    if people.len() < 2 {
        return Err(NotNamed::TooFew);
    }
    Ok(named)
}

fn name(row: &VersionRecord, live: &ReleaseId) -> Result<NamedWish, NotNamed> {
    let is_in_use = matches!(row.state, WishState::Accepted | WishState::Live) && !row.cannot_start;
    let build = row.build.as_ref().filter(|_| is_in_use);
    let build = build.ok_or_else(|| NotNamed::NotUsable(row.id.clone()))?;
    if row.parent != AppVersion::Main {
        return Err(NotNamed::BuiltOnAWish(row.id.clone()));
    }
    if build.release != *live {
        return Err(NotNamed::OtherRelease(row.id.clone()));
    }
    if row.sharing != Sharing::Private {
        return Err(NotNamed::AlreadyOnItsWay(row.id.clone()));
    }
    Ok(NamedWish {
        version: row.id.clone(),
        family: row.family.clone(),
        build: build.hash.clone(),
        author: row.author.clone(),
    })
}

/// One version against the check of one wish.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Run {
    pub version: VersionId,
    pub check_of: VersionId,
    /// Where the check looks for saved records: the family of the **version**. The code writes there,
    /// whoever wrote the check.
    pub family: FamilyId,
    /// From 1 to `ROUNDS`.
    pub round: u8,
}

/// Every version against every check, its own too. By version, check and round, in the owner's order.
pub fn runs(named: &[NamedWish]) -> Vec<Run> {
    named
        .iter()
        .flat_map(|version| runs_of(version, named))
        .collect()
}

/// This version against every check.
fn runs_of(version: &NamedWish, named: &[NamedWish]) -> Vec<Run> {
    let run = |check: &NamedWish, round| Run {
        version: version.version.clone(),
        check_of: check.version.clone(),
        family: version.family.clone(),
        round,
    };
    named
        .iter()
        .flat_map(|check| (1..=ROUNDS).map(move |round| run(check, round)))
        .collect()
}

/// What the runs show. It is evidence for the owner and no proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alike {
    /// Every version passes every check.
    Same { pick: VersionId },
    /// This one passes everyone's checks, and not every version does.
    Covers { pick: VersionId },
    /// Each version fails somebody's check.
    Different,
    /// No version passes everyone's checks, and at least one did not fail any. These runs of such versions
    /// are missing or unsure, in the order of `runs`.
    NotKnown { again: Vec<Run> },
}

/// A version passes a check if it passes it in every round. One failure counts, whatever the other round says.
/// A run that is not in `found` is unsure, and one that is not in `runs(named)` says nothing.
pub fn alike(named: &[NamedWish], found: &BTreeMap<Run, Outcome>) -> Alike {
    let says = |run: &Run| found.get(run).copied().unwrap_or(Outcome::Unsure);
    let mut serve_all = Vec::new();
    let mut again = Vec::new();
    for version in named {
        let mut runs = runs_of(version, named);
        if runs.iter().any(|run| says(run) == Outcome::Failed) {
            continue;
        }
        runs.retain(|run| says(run) == Outcome::Unsure);
        if runs.is_empty() {
            serve_all.push(&version.version);
        }
        again.extend(runs);
    }
    match serve_all.first() {
        Some(&pick) if serve_all.len() == named.len() => Alike::Same { pick: pick.clone() },
        Some(&pick) => Alike::Covers { pick: pick.clone() },
        None if again.is_empty() => Alike::Different,
        None => Alike::NotKnown { again },
    }
}
