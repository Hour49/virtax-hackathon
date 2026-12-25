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

    /// A clean point for a new version: a fresh fork of `NewBuild::parent` with these files, which no
    /// person has used.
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

    /// What is free now, and what idle forks would add. It is only a look: it keeps nothing free and puts
    /// nobody to sleep.
    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError>;

    /// Done when everything of it is gone. Repeating it does no harm.
    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBuild {
    pub version: VersionId,
    /// The clean point that it starts from. The fleet takes any one. We name that of a release's main app, also for
    /// a wish on another wish: otherwise what is only in the memory of that one's machine would come along.
    pub parent: PointId,
    /// Every file that is another one there, whole, each path once: those of all wishes on the way, and then its own
    /// change. The build in the ledger names only the last ones. They are written in one go, because PHP sees
    /// by the time of a file that it has changed.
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

/// All of it in declared sizes, because these decide what fits (spec 01, "Room").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeRoom {
    /// Free without putting anybody's app to sleep.
    pub bytes: u64,
    /// What the forks take that are awake and that nobody uses. `copy_world` and `lease` put them to sleep
    /// when they need the room. It is not in `bytes`.
    pub idle_bytes: u64,
    /// The size of an app machine, and of the database of a test world.
    pub app_bytes: u64,
    pub database_bytes: u64,
}

impl FreeRoom {
    /// How many test worlds with so many app machines each fit, if room for `kept` more app machines stays free
    /// and nobody's app goes to sleep.
    pub fn worlds(&self, apps: u64, kept: usize) -> usize {
        let kept = self.app_bytes.saturating_mul(kept as u64);
        let world = self.app_bytes.saturating_mul(apps);
        let world = world.saturating_add(self.database_bytes);
        let fit = self.bytes.saturating_sub(kept).checked_div(world);
        fit.map_or(0, |fit| usize::try_from(fit).unwrap_or(usize::MAX))
    }

    /// What so many test worlds with one app machine each take.
    pub fn taken_by(&self, worlds: usize) -> u64 {
        let world = self.app_bytes.saturating_add(self.database_bytes);
        world.saturating_mul(worlds as u64)
    }

    /// What there is for them if every idle fork goes to sleep.
    pub fn with_idle(&self) -> u64 {
        self.bytes.saturating_add(self.idle_bytes)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_fit_only_beside_the_room_that_is_kept() {
        let room = |bytes| FreeRoom {
            bytes,
            idle_bytes: 1000,
            app_bytes: 10,
            database_bytes: 20,
        };
        for (bytes, apps, kept, worlds) in [
            (39, 2, 0, 0),
            (40, 2, 0, 1),
            (119, 2, 0, 2),
            (120, 2, 0, 3),
            (120, 2, 1, 2),
            (120, 1, 3, 3),
            (5, 1, 1, 0),
        ] {
            let fit = room(bytes).worlds(apps, kept);
            assert_eq!(fit, worlds, "{bytes} {apps} {kept}");
        }
    }
}
