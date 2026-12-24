//! Who may approve, what an approval covers, and what ends it (spec 06, "What approval means").

use crate::factory;
use std::collections::BTreeSet;
use yours_core::access::PersonAccess;
use yours_core::ids::{BuildHash, PersonId};
use yours_core::serves::AppVersion;
use yours_core::sharing::SharedWish;
use yours_core::time::Time;
use yours_core::version::{Approval, Sharing, VersionRecord};

/// A click on the owner's page. `by` comes from the session on `manage`, never from the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Click {
    pub by: PersonId,
    /// The build that the page showed.
    pub build: BuildHash,
}

/// All of it is read right before the decision.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// The setting `owners`.
    pub owners: &'a [PersonId],
    pub wish: &'a SharedWish,
    /// All versions of the ledger, oldest first.
    pub versions: &'a [VersionRecord],
    /// The approval that the ledger has for the current build, also when it was taken back.
    pub approval: Option<&'a Approval>,
    /// The rows of the live database.
    pub everyone: &'a [(PersonId, PersonAccess)],
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotApproved {
    #[error("only the owner of the app can do this")]
    NotAnOwner,
    #[error("you wished for this or use it, so somebody else has to approve it")]
    OwnWish,
    /// It changed after the page was made, or there is none any more.
    #[error("this is not the current build")]
    OtherBuild,
    #[error("the owner can't answer about a version that is {0:?}")]
    NotWaiting(Sharing),
    /// Whatever the state says.
    #[error("the factory has not passed exactly this build")]
    NotTested,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotTakenBack {
    #[error("only the owner of the app can do this")]
    NotAnOwner,
    /// Also after a second click.
    #[error("this build is not approved")]
    NotApproved,
}

/// The version that this is about now: the newest one of the family that is not private. An update tests its
/// new version as a private one, so until the update is over, the old one counts.
pub fn current<'a>(wish: &SharedWish, versions: &'a [VersionRecord]) -> Option<&'a VersionRecord> {
    let mut newest_first = versions.iter().rev();
    newest_first.find(|row| row.family == wish.family && row.sharing != Sharing::Private)
}

/// Everyone whose wish or yes is part of the current build:
///
/// - the authors of the wishes that were named
/// - the author of every version of the family, and of every version with the same build
/// - whoever ever joined
/// - whoever uses a version of the family now, or one that is built on it. The ledger learns of a yes later
///   than the row, so the row counts too
/// - whoever uses a version that is not in the ledger, because then we don't know
///
/// Whoever only tries it has not said yes.
pub fn involved(facts: &Facts<'_>) -> BTreeSet<PersonId> {
    let Facts { wish, versions, .. } = facts;
    let build = current(wish, versions).and_then(hash_of);
    let is_ours = |row: &&VersionRecord| {
        row.family == wish.family || (build.is_some() && hash_of(row) == build)
    };
    let named = wish.wishes.iter().map(|named| &named.author);
    let wrote = versions.iter().filter(is_ours).map(|row| &row.author);
    let uses = facts
        .everyone
        .iter()
        .filter(|(_, access)| may_contain(access.version(), wish, versions))
        .map(|(person, _)| person);
    named
        .chain(wrote)
        .chain(&wish.joined)
        .chain(uses)
        .cloned()
        .collect()
}

fn hash_of(row: &VersionRecord) -> Option<&BuildHash> {
    row.build.as_ref().map(|build| &build.hash)
}

/// Is it a version of the shared wish, or built on one? Also yes if its rows don't lead to the main app,
/// because then we don't know.
fn may_contain(used: &AppVersion, wish: &SharedWish, versions: &[VersionRecord]) -> bool {
    let mut next = used;
    // No way without a circle is longer than this.
    for _ in 0..=versions.len() {
        let AppVersion::Wish(id) = next else {
            return false;
        };
        match versions.iter().find(|row| row.id == *id) {
            Some(row) if row.family != wish.family => next = &row.parent,
            Some(_) | None => return true,
        }
    }
    true
}

/// The owner's yes. The answer is what the ledger stores, and then the version is `Shared`. The checks come in
/// the order of `NotApproved`. The owner can also approve what was refused or taken back, if the factory has
/// passed exactly this build.
pub fn approve(click: &Click, facts: &Facts<'_>, now: Time) -> Result<Approval, NotApproved> {
    if !facts.owners.contains(&click.by) {
        return Err(NotApproved::NotAnOwner);
    }
    if involved(facts).contains(&click.by) {
        return Err(NotApproved::OwnWish);
    }
    match state_of_clicked(click, facts)? {
        Sharing::WaitingForOwner | Sharing::OwnerRefused => {}
        state @ (Sharing::Private
        | Sharing::Candidate
        | Sharing::InFactory
        | Sharing::FactoryFailed
        | Sharing::Shared) => return Err(NotApproved::NotWaiting(state)),
    }
    let report = facts.wish.factory.as_ref();
    if !report.is_some_and(|report| factory::has_passed(report, &click.build)) {
        return Err(NotApproved::NotTested);
    }
    Ok(Approval {
        build: click.build.clone(),
        by: click.by.clone(),
        at: now,
        taken_back: None,
    })
}

/// Where the current version stands, if the click is about its build.
fn state_of_clicked(click: &Click, facts: &Facts<'_>) -> Result<Sharing, NotApproved> {
    current(facts.wish, facts.versions)
        .filter(|row| hash_of(row) == Some(&click.build))
        .map(|row| stands(row, facts.approval))
        .ok_or(NotApproved::OtherBuild)
}

/// The owner's no. Then the version is `OwnerRefused`. It gives nobody anything, so an owner may refuse their
/// own wish.
pub fn refuse(click: &Click, facts: &Facts<'_>) -> Result<(), NotApproved> {
    if !facts.owners.contains(&click.by) {
        return Err(NotApproved::NotAnOwner);
    }
    match state_of_clicked(click, facts)? {
        Sharing::WaitingForOwner => Ok(()),
        state @ (Sharing::Private
        | Sharing::Candidate
        | Sharing::InFactory
        | Sharing::FactoryFailed
        | Sharing::OwnerRefused
        | Sharing::Shared) => Err(NotApproved::NotWaiting(state)),
    }
}

/// Every owner may do this at any time, also with their own wish, and also when a newer build is the current
/// one. `approval` is the one that the ledger has for the build of the click.
pub fn take_back(
    click: &Click,
    owners: &[PersonId],
    approval: Option<&Approval>,
) -> Result<(), NotTakenBack> {
    if !owners.contains(&click.by) {
        return Err(NotTakenBack::NotAnOwner);
    }
    if !approval.is_some_and(|yes| yes.covers(&click.build)) {
        return Err(NotTakenBack::NotApproved);
    }
    Ok(())
}

/// Where a version really stands. Without an approval that covers its build it is not shared, whatever its row
/// says: then it counts as refused. That is so after a crash between the two rows. The other way round proves
/// nothing: a build can be approved in another version, and this one has not been through the factory.
pub fn stands(version: &VersionRecord, approval: Option<&Approval>) -> Sharing {
    let is_covered =
        hash_of(version).is_some_and(|build| approval.is_some_and(|yes| yes.covers(build)));
    if version.sharing == Sharing::Shared && !is_covered {
        Sharing::OwnerRefused
    } else {
        version.sharing
    }
}
