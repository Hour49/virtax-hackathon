//! Are two wishes the same? (spec 06)

use std::collections::BTreeMap;
use yours_core::ids::{FamilyId, PersonId, ReleaseId, VersionId};
use yours_core::sharing::{NamedWish, Outcome};
use yours_core::version::VersionRecord;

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
    _by: &PersonId,
    _owners: &[PersonId],
    _wishes: &[VersionRecord],
    _live: &ReleaseId,
) -> Result<Vec<NamedWish>, NotNamed> {
    super::not_built()
}

/// One version against the check of one wish.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
pub fn runs(_named: &[NamedWish]) -> Vec<Run> {
    super::not_built()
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
pub fn alike(_named: &[NamedWish], _found: &BTreeMap<Run, Outcome>) -> Alike {
    super::not_built()
}
