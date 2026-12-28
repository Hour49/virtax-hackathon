//! Who may use somebody else's wish in a machine of their own, and who says yes to that (spec 13). Facts in, answer out.
//!
//! **Nothing here reads or changes `VersionRecord::sharing` or an `Approval`:** those two open a shared machine.

use crate::approval::{self, Click, involved};
use crate::joining::{is_author, uses};
use yours_core::access::{PersonAccess, Role};
use yours_core::choice::{NoReturn, can_be_used};
use yours_core::ids::{BuildHash, PersonId, ReleaseId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::sharing::SharedWish;
use yours_core::version::{UpdateRecord, VersionRecord, WishState};

/// So many people ever join one wish (starting value). An update tests the records of each of them in two worlds of
/// their own.
pub const MOST_JOINED: usize = 5;

/// Where a wish stands on its way to others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Its author has not offered it, or has stopped.
    NotOffered,
    /// The owner has not said yes to exactly the build of now.
    Waiting,
    Open,
    /// For ever.
    TakenBack,
}

/// The version that this is about: the newest one of the family that its author has kept, that has a build for the live
/// release, can start, and is built on the normal app.
pub fn current<'a>(
    wish: &SharedWish,
    versions: &'a [VersionRecord],
    live: &ReleaseId,
) -> Option<&'a VersionRecord> {
    let is_kept = |row: &VersionRecord| matches!(row.state, WishState::Accepted | WishState::Live);
    let is_for_now = |row: &VersionRecord| {
        let build = row.build.as_ref();
        build.is_some_and(|build| build.release == *live) && !row.cannot_start
    };
    versions.iter().rev().find(|row| {
        row.family == wish.family
            && row.parent == AppVersion::Main
            && is_kept(row)
            && is_for_now(row)
    })
}

fn hash_of(row: &VersionRecord) -> Option<&BuildHash> {
    row.build.as_ref().map(|build| &build.hash)
}

/// **The only place that says whether it is open.** Without a current version it is at most `Waiting`.
pub fn stands(wish: &SharedWish, versions: &[VersionRecord], live: &ReleaseId) -> Standing {
    let Some(open) = &wish.open else {
        return Standing::NotOffered;
    };
    if open.taken_back.is_some() {
        return Standing::TakenBack;
    }
    if open.offered.is_none() {
        return Standing::NotOffered;
    }
    let build = current(wish, versions, live).and_then(hash_of);
    let approved = open.approved.as_ref().map(|yes| &yes.build);
    if build.is_some() && build == approved {
        Standing::Open
    } else {
        Standing::Waiting
    }
}

/// All of it is read right before the decision.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    pub person: &'a PersonId,
    /// From the live database, like the next one. `None`: it has no such person.
    pub role: Option<Role>,
    pub author_role: Option<Role>,
    /// The row of this person.
    pub row: &'a PersonAccess,
    pub wish: &'a SharedWish,
    /// All versions of the ledger, oldest first.
    pub versions: &'a [VersionRecord],
    /// The live release.
    pub live: &'a ReleaseId,
    /// All updates of the ledger.
    pub updates: &'a [UpdateRecord],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotOffered {
    /// They have another role than the author, or nobody knows one of the two roles. **A page says the same as about a
    /// version that isn't there.**
    #[error("there is no such version")]
    NotForThem,
    /// It is their own, or they use it, or they joined once. They go back to it without a trial.
    #[error("you have said yes to this version already")]
    SaidYes,
    #[error("this change is not open to others")]
    NotOpen,
    #[error("One moment, we are updating. Please try again.")]
    Updating,
    #[error("as many people as can use this change use it already")]
    Full,
}

/// May this person try it now? The list, the start of a trial and the yes all ask this. The first reason in the order of
/// `NotOffered` is the answer.
///
/// **Only the three roles of the class app count.** `Role::Of` is a role of an app package, and nobody has thought through
/// what those may send to each other. So it fits nobody, not even itself.
pub fn offer(facts: &Facts<'_>) -> Result<VersionId, NotOffered> {
    let Facts { wish, versions, .. } = facts;
    if !Role::is_the_same(facts.role, facts.author_role) {
        return Err(NotOffered::NotForThem);
    }
    if is_author(facts.person, wish, versions)
        || uses(facts.row.version(), wish, versions)
        || wish.joined.contains(facts.person)
    {
        return Err(NotOffered::SaidYes);
    }
    if stands(wish, versions, facts.live) != Standing::Open {
        return Err(NotOffered::NotOpen);
    }
    let version = current(wish, versions, facts.live).ok_or(NotOffered::NotOpen)?;
    match can_be_used(version, facts.updates) {
        Ok(()) => {}
        Err(NoReturn::Updating) => return Err(NotOffered::Updating),
        Err(NoReturn::NotUsable | NoReturn::NotTheirs) => return Err(NotOffered::NotOpen),
    }
    if wish.joined.len() >= MOST_JOINED {
        return Err(NotOffered::Full);
    }
    Ok(version.id.clone())
}

/// What the owner's yes needs.
#[derive(Debug, Clone, Copy)]
pub struct OwnersFacts<'a> {
    /// The setting `owners`.
    pub owners: &'a [PersonId],
    pub wish: &'a SharedWish,
    pub versions: &'a [VersionRecord],
    pub live: &'a ReleaseId,
    /// The rows of the live database.
    pub everyone: &'a [(PersonId, PersonAccess)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotOpened {
    #[error("only the owner of the app can do this")]
    NotAnOwner,
    /// They wrote a version of the family, joined it once, or use one now.
    #[error("you wished for this or use it, so somebody else has to look at it")]
    OwnWish,
    /// It changed after the page was made, or there is none any more.
    #[error("this is not the current build")]
    OtherBuild,
    /// It is not offered, or open already, or taken back.
    #[error("nobody waits for an answer about this")]
    NotWaiting,
}

/// The owner's yes to the build that their page showed. The checks come in the order of `NotOpened`.
pub fn may_open(click: &Click, facts: &OwnersFacts<'_>) -> Result<(), NotOpened> {
    let OwnersFacts {
        owners,
        wish,
        versions,
        live,
        everyone,
    } = *facts;
    if !owners.contains(&click.by) {
        return Err(NotOpened::NotAnOwner);
    }
    // The same people as for a shared machine: whoever wrote it, joined it once or uses it.
    let involved = involved(&approval::Facts {
        owners,
        wish,
        versions,
        approval: None,
        everyone,
    });
    if involved.contains(&click.by) {
        return Err(NotOpened::OwnWish);
    }
    if current(wish, versions, live).and_then(hash_of) != Some(&click.build) {
        return Err(NotOpened::OtherBuild);
    }
    match stands(wish, versions, live) {
        Standing::Waiting => Ok(()),
        Standing::NotOffered | Standing::Open | Standing::TakenBack => Err(NotOpened::NotWaiting),
    }
}
