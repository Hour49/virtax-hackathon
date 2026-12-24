//! What the ledger keeps about versions, approvals and updates.

use crate::formats::change::{Change, FilePath};
use crate::formats::check::Check;
use crate::formats::release::AppSource;
use crate::ids::{
    BuildHash, FamilyId, Hash, OperationId, PersonId, PointId, ReleaseId, UpdateId, VersionId,
};
use crate::serves::AppVersion;
use crate::text::Text;
use crate::time::Time;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A wish in the user's own words.
pub type WishWords = Text<4096>;

/// Where a wish stands (spec 04, "Life of a wish").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WishState {
    Asked,
    Sorted,
    /// A setting already does this, or we do not support it.
    NotBuilt,
    Building,
    Checking,
    Trying,
    Accepted,
    Live,
    /// The user said no.
    Refused,
}

/// Where a version stands on its way to being shared (spec 06, "From private to shared").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sharing {
    Private,
    Candidate,
    InFactory,
    FactoryFailed,
    WaitingForOwner,
    OwnerRefused,
    Shared,
}

/// Which model wrote a version, so that a rebuild can be explained.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeBy {
    pub model: String,
    pub prompt_version: String,
}

/// One row of the ledger's `versions` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionRecord {
    pub id: VersionId,
    pub parent: AppVersion,
    pub family: FamilyId,
    /// Whose wish it is.
    pub author: PersonId,
    pub words: WishWords,
    pub state: WishState,
    pub sharing: Sharing,
    /// Set once a fork of it failed to start. Its people get the main app.
    pub cannot_start: bool,
    /// Set when the check has passed and the clean point is taken.
    pub build: Option<Build>,
}

/// What exists once a version has been built. All of it belongs to one build hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Build {
    pub hash: BuildHash,
    pub release: ReleaseId,
    pub change: Change,
    /// `Hash::of` every changed file, as it is after the change. The diff itself is not stored: it
    /// follows from the release and the change.
    pub files: BTreeMap<FilePath, Hash>,
    pub check: Check,
    pub clean_point: PointId,
    pub made_by: MadeBy,
}

/// The clean point of the main app of one release. The bases of two releases exist side by side while
/// an update is tested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    pub release: ReleaseId,
    pub app: AppSource,
    pub point: PointId,
    /// The clean point of a database with this release's schema and the invented school. The test
    /// worlds of a wish start from it.
    pub school: PointId,
}

/// The owner's "yes" to one exact build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub build: BuildHash,
    pub by: PersonId,
    pub at: Time,
    pub taken_back: Option<Time>,
}

/// Where an update stands (spec 05, "The update as a whole").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    Planned,
    Copied,
    Migrated,
    VersionsTested,
    Ready,
    Switching,
    Done,
    /// Ended before the switch. Nothing changed for the users.
    Stopped,
}

/// How a version came through an update's tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionResult {
    Passed,
    Failed,
    /// It passed its check, but a page looks different. The owner decides before the switch.
    NeedsPerson,
    ParentFailed,
}

/// Does a test show that the old version works with the new data? "We don't know" is unsafe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OldVersionSafety {
    Safe,
    Unsafe,
}

/// The result of one version in one update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestedVersion {
    pub result: VersionResult,
    pub old_version: OldVersionSafety,
    pub tries_left: u8,
    /// The version rebuilt on the new release, if there is one.
    pub rebuilt: Option<VersionId>,
}

/// One row of the ledger's `updates` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRecord {
    pub id: UpdateId,
    pub from: ReleaseId,
    pub to: ReleaseId,
    pub state: UpdateState,
    /// The operation that carries out the switch. The live database keeps the same ID.
    pub switch: Option<OperationId>,
    pub versions: BTreeMap<VersionId, TestedVersion>,
}
