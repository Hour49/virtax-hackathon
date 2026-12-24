//! Who may try a shared version, and what happens to their small records (spec 06, "Joining").

use yours_core::access::{CopyRecords, PersonAccess};
use yours_core::ids::{PersonId, ReleaseId, VersionId};
use yours_core::sharing::SharedWish;
use yours_core::version::{Approval, UpdateRecord, VersionRecord};

/// All of it is read right before the decision.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    pub person: &'a PersonId,
    /// The row of this person.
    pub row: &'a PersonAccess,
    pub wish: &'a SharedWish,
    /// All versions of the ledger, oldest first.
    pub versions: &'a [VersionRecord],
    /// The approval that the ledger has for the current build, also when it was taken back.
    pub approval: Option<&'a Approval>,
    /// The live release.
    pub live: &'a ReleaseId,
    /// All updates of the ledger.
    pub updates: &'a [UpdateRecord],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The current version of the shared wish.
    pub version: VersionId,
    pub records: Records,
}

/// What happens to the records of their old wish. The page says it before the trial and before the yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Records {
    /// Their old wish keeps none.
    None,
    /// They are there in the trial, and the yes copies them. The old ones stay.
    ComeAlong(CopyRecords),
    /// The two versions don't keep the same kinds of records, or nobody can say so any more. The person starts
    /// empty, and the old ones stay.
    StayBehind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotOffered {
    /// None of the wishes that the owner named is theirs.
    #[error("this version was not made for your wish")]
    NotForThem,
    /// It is their own wish, or they use it, or they joined once. They go back to it without a trial.
    #[error("you have said yes to this version already")]
    SaidYes,
    /// There is none, or the owner has not approved exactly this build, or it can't be used with the live
    /// release.
    #[error("this version is not shared")]
    NotShared,
    #[error("One moment, we are updating. Please try again.")]
    Updating,
}

/// May this person try the shared version now? The first reason in the order of `NotOffered` is the answer.
///
/// Whoever joined once is offered it again while they use their old wish, or something built on it. Only a
/// trial takes the records along that they have made there since.
///
/// Their old wish is the one that they use. If they use none of the named ones, it is the first one of theirs
/// in the owner's order. Its kinds of records are those of the version that they use, or else of the newest
/// one of the family that has a build. They come along if the shared version keeps each of these kinds, too:
/// the same name with the same pattern of keys.
pub fn offer(_facts: &Facts<'_>) -> Result<Offer, NotOffered> {
    super::not_built()
}
