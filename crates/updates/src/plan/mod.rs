//! What happens to each version in an update, and how far the update is (spec 05, "The update as a
//! whole" and "Decide").
//!
//! Everything here is a pure function of the ledger's `UpdateRecord` and of who uses what. Whoever
//! runs an update does one piece of `work`, puts what came out into `apply`, and stores the new
//! record. After a crash it reads the record and goes on. Only the signatures are here. `tests/plan`
//! says what they have to do.

mod decide;
mod versions;

pub use decide::{Decision, GoesTo, Then, decide};
pub use versions::{InUse, TreeError, Versions};

use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{BuildHash, OperationId, PersonId, ReleaseId, UpdateId, VersionId};
use yours_core::serves::AppVersion;
use yours_core::version::{
    OldVersionSafety, Part, Sharing, UpdateRecord, UpdateState, Verdict, VersionResult,
};

/// How often one version is built again on one build of its parent (starting value).
pub const MOST_TRIES: u8 = 3;

pub fn new_update(id: UpdateId, from: ReleaseId, to: ReleaseId) -> UpdateRecord {
    UpdateRecord {
        id,
        from,
        to,
        state: UpdateState::Planned,
        switch: None,
        versions: BTreeMap::new(),
    }
}

/// Something that happened. Sending the same one again changes nothing, because after a crash nobody
/// knows if the first one was stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The test databases are there.
    Copied,
    /// The database changes ran on the copy, and the plain new app was tested with the owner's
    /// checks. If it fails them, the update stops.
    Migrated { new_app: Verdict },
    /// Something about one version. It also counts after the switch, because the tries go on.
    Version(VersionId, VersionEvent),
    /// Every version has a result, and where its people can't go to a new one, the old one was
    /// tested too.
    Tested {
        /// Go on although the owner has not answered every question.
        without_the_owner: bool,
    },
    /// The new machines and clean points are there.
    Prepared,
    /// Just before the first step of the switch. From here on, only the live database can say how
    /// it ended.
    SwitchBegins(OperationId),
    /// The live database says that this switch happened.
    Switched(OperationId),
    /// The live database says that this switch did not happen and can't happen any more.
    SwitchNeverHappened(OperationId),
    /// The owner calls it off, or something failed before the switch.
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionEvent {
    /// Stored before the try begins.
    TryBegins {
        /// The new build of the parent. `None`: the main app of the new release.
        parent: Option<BuildHash>,
        number: u8,
    },
    /// The try made no version. When the platform or the AI could not be reached, nothing is sent:
    /// the same try goes on later.
    NotUsable { number: u8 },
    Built {
        number: u8,
        version: VersionId,
        build: BuildHash,
    },
    /// A test of this new build has ended.
    Found {
        build: BuildHash,
        part: Part,
        verdict: Verdict,
    },
    /// This person's small records were looked for in this new build.
    RecordsOf {
        build: BuildHash,
        person: PersonId,
        verdict: Verdict,
    },
    /// The owner looked at this build, side by side with the old one. Who may answer is checked
    /// before.
    OwnerSays {
        build: BuildHash,
        by: PersonId,
        is_fine: bool,
    },
    /// The old version was tested with the new data.
    OldVersion {
        build: BuildHash,
        safety: OldVersionSafety,
    },
}

/// Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("this can't happen when the update is {0:?}")]
    WrongState(UpdateState),
    #[error("the version is not part of this update")]
    UnknownVersion,
    /// It is about a build that is not the newest one.
    #[error("another build is the current one")]
    OtherBuild,
    #[error("the parent has another build, or nobody goes to its new version")]
    ParentNotReady,
    #[error("this is not the next try")]
    NotTheNextTry,
    #[error("there are only {MOST_TRIES} tries")]
    NoTryLeft,
    /// Only the comparison can say `LooksDifferent`, and an update never goes on with a new app
    /// that nobody is sure about.
    #[error("this test can't have this verdict")]
    WrongVerdict,
    #[error("the owner was not asked about this build")]
    NotAsked,
    #[error("some versions have no result yet: {0:?}")]
    StillTesting(Vec<VersionId>),
    #[error("the owner has not answered about {0:?}")]
    OwnerIsAsked(Vec<VersionId>),
    #[error("another switch has begun")]
    OtherSwitch,
}

/// The next record. The caller stores it before it does anything else.
///
/// A verdict about a build only gets worse, from `Passed` to `LooksDifferent` to `Failed`, because a
/// test that gives two answers proves nothing. `Unsure` gives way to any other. An old version that
/// was found unsafe stays unsafe.
pub fn apply(_: &UpdateRecord, _: &Versions, _: &Event) -> Result<UpdateRecord, Refused> {
    not_built()
}

/// Something that can be done now. All of it can be done in any order, and side by side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    /// Send `TryBegins`, then build. A try that was cut off comes again with the same number.
    Build {
        version: VersionId,
        parent: Option<BuildHash>,
        number: u8,
    },
    /// Everything that has no answer yet, or an unsure one.
    Test {
        version: VersionId,
        build: BuildHash,
        parts: BTreeSet<Part>,
        records_of: BTreeSet<PersonId>,
    },
    /// Only when its people can't go to a new version now.
    TestOldVersion {
        version: VersionId,
        build: BuildHash,
    },
    AskOwner {
        version: VersionId,
        build: BuildHash,
    },
}

/// What is left to do for the versions, parents first. Nothing before the database changes, during
/// the switch, and after the update was stopped.
pub fn work(_: &UpdateRecord, _: &Versions) -> Vec<Work> {
    not_built()
}

/// How a version came through so far. `None`: we don't know it yet, also when we don't know it of its
/// parent. While a second or third try is on its way, the last one counts.
pub fn result(_: &UpdateRecord, _: &Versions, _: &VersionId) -> Option<VersionResult> {
    not_built()
}

/// What happens to the people of a version. Without a result it is as for `Unsure`.
pub fn decision(_: &UpdateRecord, _: &Versions, _: &VersionId) -> Decision {
    not_built()
}

/// Where everyone goes at the switch, in the same order and with nobody left out. `people` are the
/// rows of the live database, read after its gate was closed. Whoever joined a version after its
/// tests has no test of their own records, so they don't go to the new one yet. A version that is
/// not part of the update gives way to the main app.
pub fn people(
    _: &UpdateRecord,
    _: &Versions,
    _: &[(PersonId, AppVersion)],
) -> Vec<(PersonId, AppVersion)> {
    not_built()
}

/// The versions that stay impossible, so the ledger's `cannot_start` is set for them: the old build
/// was found unsafe, and no try is left for the version, or for the one it is built on. Nobody is in
/// here before the switch, because until then all old versions work.
pub fn cannot_start(_: &UpdateRecord, _: &Versions) -> BTreeSet<VersionId> {
    not_built()
}

/// How a new build may be used, when the old one was used like this. What the factory found and what
/// the owner said count for one build only, so code that changed goes through both again. A refused
/// version stays refused.
pub fn sharing_of_new_build(_: Sharing, _is_same_build: bool) -> Sharing {
    not_built()
}

/// Goes away with the first real code.
#[allow(clippy::panic)]
fn not_built<T>() -> T {
    panic!("the plan of an update is not built yet")
}
