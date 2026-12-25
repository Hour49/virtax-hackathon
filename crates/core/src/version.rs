//! What the ledger keeps about versions, approvals and updates.

use crate::formats::change::{Change, FilePath};
use crate::formats::check::SavedCheck;
use crate::formats::journey::JourneyId;
use crate::formats::release::AppSource;
use crate::ids::{
    BuildHash, Epoch, FamilyId, Hash, OperationId, PersonId, PointId, ReleaseId, UpdateId,
    VersionId,
};
use crate::ports::versions::LastFailure;
use crate::serves::AppVersion;
use crate::text::Text;
use crate::time::Time;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A wish in the user's own words.
pub type WishWords = Text<4096>;

/// Where a wish stands (spec 04, "Life of a wish").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WishState {
    Asked,
    Sorted,
    /// A setting already does this, or we do not support it, or the app changed before anybody tried it.
    NotBuilt,
    Building,
    Checking,
    Trying,
    /// The user said yes. They may use another version now.
    Accepted,
    Live,
    /// The user said no, the time was up, or an update ended the trial.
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
    /// Set by the update tester, once no try is left and the old build is unsafe with the new data. Its
    /// people get the main app. A fork that does not start right now is no reason (spec 03).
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
    /// The locked check of the wish. After an update it can look for a label by another text.
    pub check: SavedCheck,
    pub clean_point: PointId,
    pub made_by: MadeBy,
}

/// What a build is made on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltOn {
    /// The main app of this release.
    Release(ReleaseId),
    /// Another wish, in exactly this build.
    Version(BuildHash),
}

impl BuildHash {
    /// `files` holds `Hash::of` every changed file, as in `Build`. How the VM runs the app needs no
    /// place of its own: a release never changes its image, and every chain of builds ends at one.
    ///
    /// It hashes JSON, which keeps the parts apart. Approvals are stored with this hash, so another
    /// format makes all of them worthless. The new texts of a check are in it: another check is another build.
    pub fn of(
        on: &BuiltOn,
        files: &BTreeMap<FilePath, Hash>,
        check: &SavedCheck,
    ) -> Result<Self, serde_json::Error> {
        let bytes = serde_json::to_vec(&(on, files, check))?;
        Ok(Self(Hash::of(&bytes)))
    }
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

impl Approval {
    /// Does this yes count for this build now?
    pub fn covers(&self, build: &BuildHash) -> bool {
        self.build == *build && self.taken_back.is_none()
    }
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

/// How a version came through an update's tests. It follows from `TestedVersion`, so it is never
/// stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VersionResult {
    Passed,
    Failed,
    /// It passed its check, but a page looks different. The owner decides before the switch.
    NeedsPerson,
    /// The parent has no new version that people go to, so there is nothing to build on.
    ParentFailed,
    /// A test ran and we don't know what it says. It never counts as passed.
    Unsure,
}

/// Does a test show that the old version works with the new data? "We don't know" is unsafe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OldVersionSafety {
    Safe,
    Unsafe,
}

/// How far one version came in one update: enough to go on after a restart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestedVersion {
    /// `None`: no try has begun.
    pub tries: Option<Tries>,
    /// `None`: not tested, so it counts as unsafe.
    pub old_version: Option<OldVersionTest>,
    /// How many rounds of tests have begun, for each new build and for the old one. A round is stored
    /// before it begins, so a crash uses it up. One that ended because of our own failure is taken off
    /// again.
    #[serde(default)]
    pub rounds: BTreeMap<BuildHash, u8>,
    /// How often the last try has begun. Each time is stored before it begins, so a crash uses it up. One
    /// that ended because of our own failure is taken off again, and a new try begins at 0.
    #[serde(default)]
    pub goes: u8,
    /// Where a new build gave no answer. If another round ends in the same place, it has failed.
    #[serde(default)]
    pub silent: BTreeMap<Part, Silence>,
    /// What last went wrong with the change, for the next try. A try whose question got no answer leaves it as it was.
    #[serde(default)]
    pub last_failure: Option<LastFailure>,
    /// Why each try did not pass, by its number, for the owner. Like the tries, it begins again when the
    /// parent is built again.
    #[serde(default)]
    pub failures: BTreeMap<u8, LastFailure>,
}

/// In one round of tests, only the tested version gave no answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Silence {
    pub build: BuildHash,
    pub round: u8,
    /// The place, and what the next try hears if it happens again.
    pub why: LastFailure,
}

/// The tries to build a version again on one build of its parent. When the parent is built again,
/// they begin at 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tries {
    /// The new build of the parent. `None`: the main app of the new release.
    pub parent: Option<BuildHash>,
    /// Of the last try. It is stored before the try begins, so a crash gives none away.
    pub number: u8,
    pub last: Try,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[expect(clippy::large_enum_variant, reason = "an update has few of them")]
pub enum Try {
    /// It has begun. After a crash it goes on with the same number.
    Running,
    /// No version came out of it.
    NotUsable,
    Built(Candidate),
}

/// A new build and everything that was found out about exactly this build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub version: VersionId,
    pub build: BuildHash,
    /// `None`: a row from before this was written down, so nobody knows. Such a row has no word about it, and
    /// the ledger takes a row only if it would write the same one again. That is why `None` is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<How>,
    pub found: BTreeMap<Part, Verdict>,
    /// Are the small records of each person who uses the version still found?
    pub records_of: BTreeMap<PersonId, Verdict>,
    /// The SHA-256 of the small records that each of them had in the copy that they were tested in. Without any it
    /// is left out, as `how` is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub had_in_the_copy: BTreeMap<PersonId, Hash>,
    pub owner: Option<OwnerAnswer>,
    /// What the comparison says nothing about, for the owner.
    #[serde(default)]
    pub not_seen: NotSeen,
}

/// What the journeys of a comparison did not reach. No text of a page or of a version is in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotSeen {
    /// The addresses of the pages that no journey opened in the tested version.
    pub pages: BTreeSet<String>,
    /// The journeys that were not played, because somebody in them neither made the wish nor is in its
    /// check, and so does not use the version.
    pub journeys: BTreeSet<JourneyId>,
    /// The first step of the wish's own check that no world could do, such as "journey check, step 2, on /assignments".
    /// The live school does not have what it needs, so nobody has seen with live data what comes after it. The version
    /// goes live only after the owner has read this (spec 05, "Which data a test has"). Left out when there is none, as
    /// `how` is in `Candidate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_step: Option<String>,
}

/// How a version was built again for a new release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// The change still fitted, and nobody asked the AI. The build keeps the old `made_by`.
    CarriedOver,
    /// The AI wrote it again.
    Rebuilt,
}

/// The tests that a new build has to pass (spec 05, "Build every version again" and "Four-way
/// check").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// The locked check of its own wish.
    OwnCheck,
    /// The checks of the versions that it is built on. Only for a version with such a parent.
    ParentChecks,
    /// The owner's checks for the new release.
    OwnerChecks,
    /// The four-way comparison.
    Comparison,
}

/// What a test says, from the one that counts least to the one that counts most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// It could not run to its end.
    Unsure,
    Passed,
    /// A person decides, and all else fits. The comparison says it: a page of the wish looks different. Or its own
    /// check: without the wish it does not fail as it should, so it proves nothing.
    LooksDifferent,
    Failed,
}

/// What the owner said about a build that `LooksDifferent`, or that they have read about its `check_step`. It is not an
/// approval for sharing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnerAnswer {
    pub by: PersonId,
    pub is_fine: bool,
    /// The yes was also to pages that could not be shown. False is left out, as in the rows of an older program,
    /// which did not write it down.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub also_unseen: bool,
}

/// The test of the old version with the new data. It counts for this build only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OldVersionTest {
    pub build: BuildHash,
    pub safety: OldVersionSafety,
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
    /// Who used a version when the switch was about to begin.
    #[serde(default)]
    pub used_before: BTreeMap<PersonId, UsedBefore>,
    /// How many switches went back because the live database could not be reached. Zero is left out, as `how`
    /// is in `Candidate`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lost_switches: u8,
    /// How many copies of the live system it takes after the first one, with the newest one. Stored before that one is
    /// taken. Zero is left out.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub later_copies: u8,
    /// The owner said "go on without an answer", and is not asked again in this update. `false` is left out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub without_the_owner: bool,
    /// Why it stopped, for the owner.
    #[serde(default)]
    pub why_stopped: Option<String>,
    /// Nothing of its tests is left, and the next update may begin.
    #[serde(default)]
    pub cleared_up: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde calls it with a reference
fn is_zero(number: &u8) -> bool {
    *number == 0
}

/// So that a person whose version could not come along is told so (`choice::after_the_update`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedBefore {
    pub version: VersionId,
    /// The highest one that the person had. The switch gives the next one.
    pub last_epoch: Epoch,
}
