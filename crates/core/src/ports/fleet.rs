//! Machines for the rest of the program (spec 01, "What it offers the rest").

use crate::Answer;
use crate::formats::change::SourceFile;
use crate::formats::release::AppSource;
use crate::ids::{
    Epoch, MachineId, PersonId, PointId, ReleaseId, TestWorldId, UpdateId, VersionId,
};
use crate::lease::Lease;
use crate::ports::platform::PlatformError;
use crate::serves::{Serves, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub trait Fleet: Send + Sync {
    /// The clean point of a release's main app. The bases of two releases can exist side by side.
    /// Repeating it gives the same point. It does not make the release live: only the switch in the
    /// live database does.
    ///
    /// The caller makes `school` first: the clean point of a database with this release's schema and
    /// the invented school. If there is no such point, the answer is `NotBuilt`. From an `Ok` on, it
    /// belongs to this release and goes away with it. So a school that belongs to another release is
    /// refused with `OtherBase`, and nothing is recorded.
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError>;

    /// A machine for building a change, started from the clean point of a version or a release. It
    /// reaches test data only.
    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError>;

    /// A clean point for a new version: a fresh fork of the parent with these files, which no person
    /// has used.
    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError>;

    /// A machine that is ready to answer. Many calls for one sleeping or missing machine wake or
    /// start it once. A trial is a private fork like any other: its epoch is the trial's. For the
    /// main app, the caller asks `ReleaseState::live` for the release. The fleet does not know which
    /// one is live. In a test world, `serves` must be what the world was made for.
    /// A machine that failed is never the answer: a new one replaces it. Only the machine of a test
    /// world is not replaced. There the answer is `CannotStart`, and the caller makes a new world.
    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError>;

    /// A new test world with a database of its own. All its machines are ready, or none is left.
    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError>;

    /// How much room so many test worlds with one app need, all at the same time, and how much there is now.
    /// It is only a look: it keeps no room free and puts nobody to sleep. An idle fork counts as room, because
    /// `copy_world` puts it to sleep for that.
    fn room_for_worlds(&self, worlds: u32) -> Answer<'_, WorldRoom, FleetError>;

    /// Done when everything of it is gone. Repeating it does no harm.
    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBuild {
    pub version: VersionId,
    /// The clean point of the parent: a version, or the main app of a release.
    pub parent: PointId,
    /// Every changed file, whole.
    pub files: Vec<SourceFile>,
}

/// What a test world is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldCopy {
    pub made_for: MadeFor,
    pub app: PointId,
    /// What runs in the app machine: the main app of a release, or a version as `Shared`, because
    /// all test people use the same machine.
    pub serves: Serves,
    pub database: PointId,
    /// A second app machine on the same database, for the test of an old version beside the new app.
    pub beside: Option<SecondApp>,
}

/// It runs something else than the first one, because `lease` tells them apart by that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondApp {
    pub app: PointId,
    pub serves: Serves,
}

/// Room for test worlds. Both numbers are declared sizes (spec 01, "Room").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldRoom {
    pub needs_bytes: u64,
    pub there_bytes: u64,
}

impl WorldRoom {
    pub fn is_enough(&self) -> bool {
        self.needs_bytes <= self.there_bytes
    }
}

/// What a test world is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MadeFor {
    Update(UpdateId),
    /// Running the check of a new wish.
    Check(VersionId),
}

/// Its database starts with a closed gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestWorld {
    pub id: TestWorldId,
    pub app: MachineId,
    pub database: MachineId,
    /// There exactly if the `WorldCopy` had one.
    pub beside: Option<SecondMachine>,
}

/// The second app machine of a test world, and what runs in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondMachine {
    pub app: MachineId,
    pub serves: Serves,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Retire {
    World(TestWorldId),
    /// Every test world that was made for this, also a half-made one that nobody can name after a
    /// crash. It covers each `copy_world` that had begun before this call. Whoever makes test worlds
    /// calls it first. The operation that made the machines says what they are for.
    Worlds(MadeFor),
    /// All machines and clean points of a version, also of a `publish` that began before this call and
    /// whose answer nobody got, after a restart too. Its record then has no build any more.
    Version(VersionId),
    /// Only the machines of a version, for example after an approval was taken back.
    Machines(VersionId),
    /// The private machines of these people in the live system from before this epoch of theirs, of
    /// whatever version. Nobody can use one any more. An epoch never goes down, so an answer about the
    /// epochs that is a little old still names no machine that somebody can use.
    OldForks(BTreeMap<PersonId, Epoch>),
    /// The machine of a release's main app, its base and its test school. Forks that were made from it stay.
    Release(ReleaseId),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FleetError {
    /// No room, and no idle fork to put to sleep.
    #[error("no room")]
    Full,
    /// Not ready within the time limit. It goes on starting: show the "starting" page.
    #[error("still starting")]
    StillStarting,
    /// The app inside does not answer its health page.
    #[error("the version cannot start: {why}")]
    CannotStart { why: String },
    /// The version, release, test world or point does not exist, or not any more.
    #[error("there is no clean point for it")]
    NotBuilt,
    /// This release already has a base, and from another app or with another test school. A release
    /// never changes. Or the test school belongs to another release.
    #[error("the release has another app or test school, or the school belongs to another release")]
    OtherBase,
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Ledger(#[from] crate::ports::ledger::LedgerError),
}
