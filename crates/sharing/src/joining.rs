//! Who may try a shared version, and what happens to their small records (spec 06, "Joining").

use crate::approval::{current, stands};
use yours_core::access::{CopyRecords, PersonAccess};
use yours_core::choice::{NoReturn, can_be_used, works_with};
use yours_core::formats::check::RecordKind;
use yours_core::ids::{PersonId, ReleaseId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::sharing::{NamedWish, SharedWish};
use yours_core::version::{Approval, Sharing, UpdateRecord, VersionRecord};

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
pub fn offer(facts: &Facts<'_>) -> Result<Offer, NotOffered> {
    let Facts { wish, versions, .. } = facts;
    if named_of(facts).next().is_none() {
        return Err(NotOffered::NotForThem);
    }
    let is_own = is_author(facts.person, wish, versions);
    let has_left = wish.joined.contains(facts.person) && wish_in_use(facts).is_none();
    if is_own || uses(facts.row.version(), wish, versions) || has_left {
        return Err(NotOffered::SaidYes);
    }
    let version = shared_now(facts)?;
    Ok(Offer {
        version: version.id.clone(),
        records: records(facts, version),
    })
}

/// The current version, if everybody it was made for may use it now.
fn shared_now<'a>(facts: &Facts<'a>) -> Result<&'a VersionRecord, NotOffered> {
    let version = current(facts.wish, facts.versions)
        .filter(|row| stands(row, facts.approval) == Sharing::Shared);
    let version = version.ok_or(NotOffered::NotShared)?;
    let build = version.build.as_ref();
    if !build.is_some_and(|it| works_with(&version.id, it, facts.live, facts.updates)) {
        return Err(NotOffered::NotShared);
    }
    match can_be_used(version, facts.updates) {
        Ok(()) => Ok(version),
        Err(NoReturn::Updating) => Err(NotOffered::Updating),
        Err(NoReturn::NotUsable | NoReturn::NotTheirs) => Err(NotOffered::NotShared),
    }
}

/// The version in use, and then everything that it is built on.
fn with_parents<'a>(
    used: &AppVersion,
    versions: &'a [VersionRecord],
) -> impl Iterator<Item = &'a VersionRecord> {
    let find = |used: &AppVersion| match used {
        AppVersion::Main => None,
        AppVersion::Wish(id) => versions.iter().find(|row| row.id == *id),
    };
    let chain = std::iter::successors(find(used), move |row| find(&row.parent));
    // No way without a circle is longer than this.
    chain.take(versions.len())
}

/// Is the shared version their own wish?
pub(crate) fn is_author(person: &PersonId, wish: &SharedWish, versions: &[VersionRecord]) -> bool {
    let mut family = versions.iter().filter(|row| row.family == wish.family);
    family.any(|row| row.author == *person)
}

/// Is it a version of the shared wish, or built on one?
pub(crate) fn uses(used: &AppVersion, wish: &SharedWish, versions: &[VersionRecord]) -> bool {
    with_parents(used, versions).any(|row| row.family == wish.family)
}

/// The wishes of this person that the owner named, in the owner's order.
fn named_of<'a>(facts: &Facts<'a>) -> impl Iterator<Item = &'a NamedWish> {
    let (person, wishes) = (facts.person, &facts.wish.wishes);
    wishes.iter().filter(move |named| named.author == *person)
}

/// The version of their old wish that they use now, also below something built on it.
fn wish_in_use<'a>(facts: &Facts<'a>) -> Option<&'a VersionRecord> {
    let is_theirs = |row: &&VersionRecord| named_of(facts).any(|named| named.family == row.family);
    with_parents(facts.row.version(), facts.versions).find(is_theirs)
}

/// What a yes to this version of the shared wish does to the records of their old one.
pub(crate) fn records(facts: &Facts<'_>, shared: &VersionRecord) -> Records {
    let old = wish_in_use(facts).or_else(|| {
        let named = named_of(facts).next()?;
        let mut newest_first = facts.versions.iter().rev();
        newest_first.find(|row| row.family == named.family && row.build.is_some())
    });
    let Some((old, kinds)) = old.and_then(|old| Some((old, kinds_of(old)?))) else {
        return Records::StayBehind;
    };
    if kinds.is_empty() {
        return Records::None;
    }
    let kept = kinds_of(shared).unwrap_or_default();
    let is_kept = |kind: &RecordKind| {
        kept.iter()
            .any(|one| one.name == kind.name && one.key_pattern == kind.key_pattern)
    };
    if kinds.iter().all(is_kept) {
        Records::ComeAlong(CopyRecords {
            from: old.family.clone(),
            to: shared.family.clone(),
        })
    } else {
        Records::StayBehind
    }
}

/// `None`: it has no build, so nobody can say what it keeps.
fn kinds_of(version: &VersionRecord) -> Option<&[RecordKind]> {
    let build = version.build.as_ref()?;
    Some(build.check.names().records.as_slice())
}
