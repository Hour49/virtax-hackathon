//! What the run of an update asks for and does not do itself. `apps/control` connects the sides.

use crate::Answer;
use crate::formats::check::Check;
use crate::formats::release::{AppSource, Migration};
use crate::ids::{PointId, ReleaseId, UpdateId, VersionId};
use crate::ports::fleet::TestWorld;
use crate::ports::versions::{CheckError, LastFailure};
use crate::version::{Build, BuiltOn, OldVersionSafety, Verdict, VersionRecord};

/// Releases that are ready to be read. The ledger has only their IDs, and after a restart the run needs
/// the rest again.
pub trait Releases: Send + Sync {
    fn release<'a>(&'a self, id: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError>;
}

/// A release never changes, so asking twice gives the same.
#[derive(Debug, Clone, PartialEq)]
pub struct NewRelease {
    pub id: ReleaseId,
    pub app: AppSource,
    /// The database changes, in order.
    pub migrations: Vec<Migration>,
    /// The owner's checks of the plain new app, and never none.
    pub owner_checks: Vec<Check>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseError {
    #[error("there is no such release")]
    Missing,
    #[error("the release cannot be used: {why}")]
    Damaged { why: String },
    #[error("the release cannot be read now: {why}")]
    Failed { why: String },
}

/// One try to build a version again: the merge if it still fits, or else the AI, and then a clean point
/// (spec 05, "Build every version again").
pub trait Rebuilder: Send + Sync {
    /// Every try starts from a new fork. After a crash the same order comes again, and what the first
    /// one left was retired before. Counting the tries and testing the result is the caller's job.
    fn build<'a>(&'a self, order: &'a BuildOrder) -> Answer<'a, Build, NoBuild>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuildOrder {
    pub update: UpdateId,
    /// The version as it runs now, with its change, its check and its words.
    pub old: VersionRecord,
    /// The ID for the new one.
    pub version: VersionId,
    pub release: ReleaseId,
    pub on: BuiltOn,
    /// The clean point of what it is built on.
    pub parent: PointId,
    /// From 1.
    pub number: u8,
    /// Why the try before came to nothing. `None` for the first one, and when a restart came between.
    pub last_failure: Option<LastFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoBuild {
    /// It counts as a try.
    #[error("nothing usable came out: {why}")]
    NotUsable { why: String },
    /// The platform or the AI could not be reached. The same try goes on later.
    #[error("it cannot be built now: {why}")]
    NotNow { why: String },
}

/// The comparison of the four worlds (spec 05, "Four-way check").
pub trait FourWay: Send + Sync {
    /// Sends all of them the same journeys. An `Ok` with `Unsure` says that they could not be compared
    /// to the end.
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError>;
}

/// The gate of each is open, and the test people of the check use the version in `with_wish` ones.
#[derive(Debug, Clone)]
pub struct Worlds<'a> {
    pub check: &'a Check,
    pub old: &'a TestWorld,
    pub old_again: &'a TestWorld,
    pub old_with_wish: &'a TestWorld,
    pub new: &'a TestWorld,
    pub new_with_wish: &'a TestWorld,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub verdict: Verdict,
    /// For the next try. Only when it failed.
    pub failure: Option<LastFailure>,
}

/// The old version, mixed with the new app on one database with the new data (spec 05, "Is the old
/// version still safe?").
pub trait OldWithNew: Send + Sync {
    /// Its worlds are made for this update, so the end of the update finds them. `Ok(None)`: we don't
    /// know.
    fn test<'a>(
        &'a self,
        update: &'a UpdateId,
        old: &'a VersionRecord,
        release: &'a NewRelease,
    ) -> Answer<'a, Option<OldVersionSafety>, CheckError>;
}
