//! Machines for the rest of the program (spec 01, "What it offers the rest").

use crate::Answer;
use crate::formats::change::SourceFile;
use crate::formats::release::AppSource;
use crate::ids::{MachineId, PointId, TestWorldId, UpdateId, VersionId};
use crate::lease::Lease;
use crate::ports::platform::PlatformError;
use crate::serves::{AppVersion, Serves, World};

pub trait Fleet: Send + Sync {
    /// A clean point of a release's main app.
    fn build_base<'a>(&'a self, app: &'a AppSource) -> Answer<'a, PointId, FleetError>;

    /// A machine for building a change, started from this version's clean point. It reaches test
    /// data only.
    fn workspace<'a>(&'a self, from: &'a AppVersion) -> Answer<'a, Lease, FleetError>;

    /// A clean point for a new version: a fresh fork of the parent's clean point with these files,
    /// which no person has used.
    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError>;

    /// A machine that is ready to answer. Many calls for one sleeping or missing machine wake or
    /// start it once. A trial is a private fork like any other: its epoch is the trial's.
    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError>;

    /// A new test world with a database of its own.
    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError>;

    /// Done when everything of it is gone. Repeating it does no harm.
    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBuild {
    pub version: VersionId,
    pub parent: AppVersion,
    /// Every changed file, whole.
    pub files: Vec<SourceFile>,
}

/// What a test world is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldCopy {
    pub made_for: MadeFor,
    pub app: PointId,
    pub database: PointId,
}

/// What a test world is for.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Retire {
    World(TestWorldId),
    /// All machines and the clean point of a version.
    Version(VersionId),
    /// Only the machines of a version, for example after an approval was taken back.
    Machines(VersionId),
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
    #[error("there is no clean point for it")]
    NotBuilt,
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Ledger(#[from] crate::ports::ledger::LedgerError),
}
