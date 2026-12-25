//! What happens to each version in an update, and how far the update is (spec 05, "The update as a
//! whole" and "Decide").
//!
//! Everything here is a pure function of the ledger's `UpdateRecord` and of who uses what. Whoever
//! runs an update does one piece of `work`, puts what came out into `apply`, and stores the new
//! record. After a crash it reads the record and goes on.
//!
//! The record keeps only what happened. How a version stands (`standing.rs`) follows from it each
//! time, so nothing can say "passed" that the answers don't show.

mod apply;
mod comparison;
mod decide;
mod standing;
mod versions;
mod work;

pub use apply::apply;
pub use comparison::{PageFinding, verdict_of};
pub use decide::{Decision, GoesTo, Then, decide};
pub use standing::{
    Doubt, cannot_start, decision, doubt, left_behind, nobody_saw, people, result, rounds,
};
pub(crate) use standing::{
    last_has_failed, last_try, no_is_final, old_version, waits_for_the_owner,
};
pub use versions::{InUse, TreeError, Versions};
pub(crate) use work::needs_old_version;
pub use work::work;

use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{BuildHash, Hash, OperationId, PersonId, ReleaseId, UpdateId, VersionId};
use yours_core::ports::versions::LastFailure;
use yours_core::version::{
    How, NotSeen, OldVersionSafety, Part, Sharing, UpdateRecord, UpdateState, Verdict,
};

/// How often one version is built again on one build of its parent (starting value).
pub const MOST_TRIES: u8 = 3;

/// How many rounds of tests one build gets when they say nothing (starting value). A hostile version can
/// cause that on purpose, for example when it hangs up during a save.
pub const MOST_ROUNDS: u8 = 3;

/// How often one try begins when it comes to no end (starting value). A hostile version can cause that on
/// purpose, for example when it ends its own machine.
pub const MOST_GOES: u8 = 3;

/// How many switches may go back because the live database could not be reached (starting value). Each one
/// holds everybody's pages, and can start the old database again.
pub const MOST_LOST_SWITCHES: u8 = 3;

/// How many copies of the live system one update takes, with the first one (starting value). Each one holds the
/// saves for a moment. Without a limit, somebody who saves all the time could hold up the update for everybody.
pub const MOST_COPIES: u8 = 3;

pub fn new_update(id: UpdateId, from: ReleaseId, to: ReleaseId) -> UpdateRecord {
    UpdateRecord {
        id,
        from,
        to,
        state: UpdateState::Planned,
        switch: None,
        versions: BTreeMap::new(),
        used_before: BTreeMap::new(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: false,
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
    /// The owner does not want to answer now, and is not asked again in this update.
    WithoutTheOwner,
    /// These people have other small records now than in the copy that they were tested in. Their answers are taken
    /// back, and they are tested in a new copy. Stored before it is taken.
    SavedSince {
        /// The number of the new copy, from 2 to `MOST_COPIES`.
        copy: u8,
        people: BTreeMap<VersionId, BTreeSet<PersonId>>,
    },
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
    /// The same, and nothing is wrong with the update: it can be tried again, under a new operation.
    SwitchPutOff(OperationId),
    /// The same, because the live database could not be reached. `MOST_LOST_SWITCHES` of them stop the update,
    /// and then the owner reads the `why` of the last one.
    SwitchLost { switch: OperationId, why: String },
    /// The owner calls it off, or something failed before the switch.
    Stopped,
    /// It is over, and nothing of its tests is left.
    ClearedUp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionEvent {
    /// Stored before the try begins.
    TryBegins {
        /// The new build of the parent. `None`: the main app of the new release.
        parent: Option<BuildHash>,
        number: u8,
    },
    /// Stored before each time that the try begins, the first one together with `TryBegins`.
    GoBegins {
        number: u8,
        /// From 1 to `MOST_GOES`.
        go: u8,
    },
    /// This go came to no end because of a failure of our own, so it does not count.
    GoGivenBack { number: u8, go: u8 },
    /// Why this try did not pass. Stored together with the event that says so.
    TryFails { number: u8, why: LastFailure },
    /// Stored before the tests of this build begin: a new one, or the old one that people use now.
    TestsBegin {
        build: BuildHash,
        /// From 1 to `MOST_ROUNDS`.
        round: u8,
    },
    /// This round ended because of a failure of our own, so it does not count. What it found out stays.
    /// Whoever sends it knows that it was ours (spec 05, "Whose fault is it?").
    RoundGivenBack { build: BuildHash, round: u8 },
    /// The try made no version. When the platform or the AI could not be reached, nothing is sent:
    /// the same try goes on later.
    NotUsable { number: u8 },
    /// The AI gave no answer, and that uses up the try like `NotUsable`. It is no failure of the change, so no
    /// `TryFails` comes with it: only the owner reads this reason, and the next try hears what this one has heard.
    NoAnswer { number: u8 },
    Built {
        number: u8,
        version: VersionId,
        build: BuildHash,
        how: How,
    },
    /// A test of this new build has ended. For the comparison, `verdict_of` makes the verdict.
    Found {
        build: BuildHash,
        part: Part,
        verdict: Verdict,
    },
    /// What the comparison of this new build says nothing about. Stored together with its verdict.
    NotSeen { build: BuildHash, not_seen: NotSeen },
    /// Only this new build gave no answer in this part. The first time we don't know why. When a later
    /// round ends in the same place, the part has failed, and the next try hears `why`. Send it after
    /// `TestsBegin`.
    Silent {
        build: BuildHash,
        part: Part,
        why: LastFailure,
    },
    /// This person's small records were looked for in this new build.
    RecordsOf {
        build: BuildHash,
        person: PersonId,
        verdict: Verdict,
    },
    /// What this person had in the copy, before anybody opened a page there. Stored together with the answer.
    HadInTheCopy {
        build: BuildHash,
        person: PersonId,
        /// One hash of all their small records.
        had: Hash,
    },
    /// The owner looked at this build, side by side with the old one, or has read what nobody saw of it. Then
    /// there is only a yes. Who may answer is checked before.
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
    #[error("this is not the next round of tests")]
    NotTheNextRound,
    #[error("there are only {MOST_ROUNDS} rounds of tests")]
    NoRoundLeft,
    #[error("this is not the next go at this try")]
    NotTheNextGo,
    #[error("one try begins only {MOST_GOES} times")]
    NoGoLeft,
    /// Only the comparison and its own check can say `LooksDifferent`, and an update never goes on with a new
    /// app that nobody is sure about.
    #[error("this test can't have this verdict")]
    WrongVerdict,
    #[error("the owner was not asked about this build")]
    NotAsked,
    #[error("some versions have no result yet: {0:?}")]
    StillTesting(Vec<VersionId>),
    #[error("the owner has not answered about {0:?}")]
    OwnerIsAsked(Vec<VersionId>),
    #[error("this is not the next copy, or {MOST_COPIES} were taken")]
    NotTheNextCopy,
    #[error("another switch has begun")]
    OtherSwitch,
}

/// Something that can be done now. All of it can be done in any order, and side by side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    /// Send `TryBegins` and `GoBegins`, then build. A try that was cut off comes again with the same number.
    Build {
        version: VersionId,
        parent: Option<BuildHash>,
        number: u8,
    },
    /// Everything that has no answer yet, or an unsure one. Send `TestsBegin` first.
    Test {
        version: VersionId,
        build: BuildHash,
        parts: BTreeSet<Part>,
        records_of: BTreeSet<PersonId>,
    },
    /// Only when its people can't go to a new version now. Send `TestsBegin` first.
    TestOldVersion {
        version: VersionId,
        build: BuildHash,
    },
    AskOwner {
        version: VersionId,
        build: BuildHash,
    },
}

/// How a new build may be used, when the old one was used like this. What the factory found and what
/// the owner said count for one build only, so code that changed goes through both again. A refused
/// version stays refused.
pub fn sharing_of_new_build(before: Sharing, is_same_build: bool) -> Sharing {
    if is_same_build {
        return before;
    }
    match before {
        Sharing::Private | Sharing::OwnerRefused => before,
        Sharing::Candidate
        | Sharing::InFactory
        | Sharing::FactoryFailed
        | Sharing::WaitingForOwner
        | Sharing::Shared => Sharing::Candidate,
    }
}
