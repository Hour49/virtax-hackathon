//! Who may use somebody else's wish in a machine of their own, and who says yes to that (spec 13). Facts in, answer out.
//!
//! **Nothing here reads or changes `VersionRecord::sharing` or an `Approval`:** those two open a shared machine.

use crate::approval::Click;
use crate::not_built;
use yours_core::access::{PersonAccess, Role};
use yours_core::ids::{PersonId, ReleaseId, VersionId};
use yours_core::sharing::SharedWish;
use yours_core::version::{UpdateRecord, VersionRecord};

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
    _wish: &SharedWish,
    _versions: &'a [VersionRecord],
    _live: &ReleaseId,
) -> Option<&'a VersionRecord> {
    not_built()
}

/// **The only place that says whether it is open.** Without a current version it is at most `Waiting`.
pub fn stands(_wish: &SharedWish, _versions: &[VersionRecord], _live: &ReleaseId) -> Standing {
    not_built()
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
pub fn offer(_facts: &Facts<'_>) -> Result<VersionId, NotOffered> {
    not_built()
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
pub fn may_open(_click: &Click, _facts: &OwnersFacts<'_>) -> Result<(), NotOpened> {
    not_built()
}
