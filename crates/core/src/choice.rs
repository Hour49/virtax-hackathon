//! Which machine answers a person (spec 03, "Which machine answers?").

use crate::access::PersonAccess;
use crate::ids::{Epoch, PersonId, ReleaseId, VersionId};
use crate::serves::{AppVersion, Serves};
use crate::sharing::SharedWish;
use crate::time::Time;
use crate::version::{
    Build, Candidate, OldVersionSafety, Part, TestedVersion, Try, UpdateRecord, UpdateState,
    Verdict, VersionRecord, WishState,
};

/// Which of our addresses the person came through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Address {
    /// `app.<host>`
    App,
    /// `try.<host>`
    Try,
}

/// What a person's row asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    Main {
        epoch: Epoch,
    },
    /// Look the version up in the ledger, then ask `WantedVersion::destination`.
    Version(WantedVersion),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WantedVersion {
    pub version: VersionId,
    pub epoch: Epoch,
    /// A trial always runs in a fork of its own, also when the version is shared.
    pub is_trial: bool,
    /// The epoch the person has on the main app, in case the version cannot start.
    pub main_epoch: Epoch,
}

/// What the ledger says about a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionFacts {
    /// The owner approved exactly this build, and has not taken it back.
    pub is_shared: bool,
    pub cannot_start: bool,
}

/// Where the request goes, and the epoch for its pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub serves: Serves,
    pub epoch: Epoch,
    pub notice: Option<Notice>,
}

/// Something our own page says around the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// "Your version could not start, so this is the normal app."
    VersionCannotStart,
    /// "This change was taken back, so this is the normal app." An owner has taken somebody else's change back (spec 13).
    TakenBack,
    /// "The app was updated, and your version could not come along, because ... This is the normal app. ..."
    VersionLeftBehind(WhyNot),
    /// "The app was updated, and your version came along."
    VersionCameAlong,
    /// "The app was updated. You keep your old version for now, because ..."
    OldVersionStays(WhyNot),
    /// "The app was updated." All that we know, or all there is to say.
    AppUpdated,
}

/// Why nobody goes to the new build of a version. It only explains: where a person is now says the live
/// database, and never this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyNot {
    /// A test failed.
    DidNotWork,
    /// A page looks different now, and the owner has not said yes to it.
    LooksDifferent,
    /// It is built on another version that nobody goes to.
    BuiltOnAnother,
    /// No test failed, and not all of them could say something. Also when it was in no test.
    NotSure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the person is not trying a version, or the time is up")]
pub struct NoTrial;

/// What the update that made this release live did with a person who used a version (spec 03, "What a
/// person hears after an update"). As soon as they choose something themselves, they get a new epoch, and
/// this is over.
///
/// `None` also for somebody whose row has a version that no switch would give them: we don't make a
/// sentence of that.
pub fn after_the_update(
    person: &PersonId,
    access: &PersonAccess,
    live: &ReleaseId,
    updates: &[UpdateRecord],
) -> Option<Notice> {
    let (update, before) = updates.iter().find_map(|update| {
        let before = update.used_before.get(person)?;
        let is_live = update.state == UpdateState::Done && update.to == *live;
        let brought_here = before.last_epoch.next().ok() == Some(access.epoch());
        (is_live && brought_here).then_some((update, before))
    })?;
    let tested = update.versions.get(&before.version);
    match access.version() {
        AppVersion::Main => Some(Notice::VersionLeftBehind(why_not(tested))),
        AppVersion::Wish(now) if *now == before.version => {
            Some(Notice::OldVersionStays(why_not(tested)))
        }
        AppVersion::Wish(now) => {
            let came_along = new_build(tested).is_some_and(|new| new.version == *now);
            came_along.then_some(Notice::VersionCameAlong)
        }
    }
}

fn new_build(tested: Option<&TestedVersion>) -> Option<&Candidate> {
    match &tested?.tries.as_ref()?.last {
        Try::Built(new) => Some(new),
        Try::Running | Try::NotUsable => None,
    }
}

/// `None`: the version was in no test. Ask it only about a version whose people did not go to the new build.
pub fn why_not(tested: Option<&TestedVersion>) -> WhyNot {
    let Some(tested) = tested else {
        return WhyNot::NotSure;
    };
    let Some(tries) = &tested.tries else {
        return WhyNot::BuiltOnAnother;
    };
    match &tries.last {
        Try::NotUsable => WhyNot::DidNotWork,
        Try::Running => WhyNot::NotSure,
        Try::Built(new) => why_not_this_build(new),
    }
}

/// A failed test is the reason, whatever else is open.
fn why_not_this_build(new: &Candidate) -> WhyNot {
    let mut verdicts = new.found.values().chain(new.records_of.values());
    let looks_different = new.found.get(&Part::Comparison) == Some(&Verdict::LooksDifferent);
    let owner_said_yes = new.owner.as_ref().is_some_and(|owner| owner.is_fine);
    if verdicts.any(|verdict| *verdict == Verdict::Failed) {
        WhyNot::DidNotWork
    } else if looks_different && !owner_said_yes {
        WhyNot::LooksDifferent
    } else {
        WhyNot::NotSure
    }
}

/// Why a person can't go back to a version now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoReturn {
    /// It is somebody else's, and they never said yes to it.
    #[error("this version is somebody else's")]
    NotTheirs,
    /// They never said yes to it, or it is gone, or it does not work with the live release.
    #[error("this version cannot be used")]
    NotUsable,
    /// Try again when the update is over.
    #[error("an update is going on")]
    Updating,
}

/// May this person go back to this accepted version? Ask it for every ID that a person sends, right before
/// `AccessChange::MoveTo`, and `works_with` too. `updates` are all updates of the ledger, and `shared` is
/// what it has about the family of the version.
///
/// It is theirs if they wished for it, or if they once joined it. Whoever's wish was only named as alike has
/// to try the shared version first. It needs no approval: without one, they get a fork of their own. But if an owner has taken
/// it back (spec 13), it is only its author's. **The role is not asked here:** that needs the live database.
pub fn may_return(
    person: &PersonId,
    version: &VersionRecord,
    shared: Option<&SharedWish>,
    updates: &[UpdateRecord],
) -> Result<(), NoReturn> {
    let joined = shared
        .is_some_and(|shared| shared.family == version.family && shared.joined.contains(person));
    let is_back = shared.is_some_and(SharedWish::is_taken_back);
    if version.author != *person && (!joined || is_back) {
        return Err(NoReturn::NotTheirs);
    }
    can_be_used(version, updates)
}

/// Could anybody start to use this accepted version now? Ask `works_with` too.
///
/// The state alone does not say it: an update builds a version again with the state of the old one, before
/// any test, and what failed stays in the ledger until the update is cleared up.
pub fn can_be_used(version: &VersionRecord, updates: &[UpdateRecord]) -> Result<(), NoReturn> {
    let is_accepted = matches!(version.state, WishState::Accepted | WishState::Live);
    let build = version.build.as_ref().filter(|_| is_accepted);
    let build = build.ok_or(NoReturn::NotUsable)?;
    if version.cannot_start {
        return Err(NoReturn::NotUsable);
    }
    let is_in_the_way = |update: &UpdateRecord| match update.state {
        _ if update.cleared_up => false,
        // Nobody has looked yet which versions are left.
        UpdateState::Switching | UpdateState::Done => true,
        // It is one of its new versions.
        UpdateState::Planned
        | UpdateState::Copied
        | UpdateState::Migrated
        | UpdateState::VersionsTested
        | UpdateState::Ready
        | UpdateState::Stopped => update.to == build.release,
    };
    if updates.iter().any(is_in_the_way) {
        return Err(NoReturn::Updating);
    }
    Ok(())
}

/// Does this build work with the live release? It is made for it, or the finished update to it has tested
/// exactly this build as an old version, and it was safe. `updates` are all updates of the ledger.
///
/// `can_be_used` says nothing about this. A version that an update has replaced keeps its build as long as
/// another one is built on it. Nobody has tested that build with the new data, and only this refuses it.
pub fn works_with(
    version: &VersionId,
    build: &Build,
    live: &ReleaseId,
    updates: &[UpdateRecord],
) -> bool {
    let found_it_safe = |update: &UpdateRecord| {
        let is_the_one = update.state == UpdateState::Done && update.to == *live;
        let tested = update.versions.get(version).filter(|_| is_the_one);
        let test = tested.and_then(|tested| tested.old_version.as_ref());
        test.is_some_and(|test| test.build == build.hash && test.safety == OldVersionSafety::Safe)
    };
    build.release == *live || updates.iter().any(found_it_safe)
}

pub fn wanted(address: Address, access: &PersonAccess, now: Time) -> Result<Wanted, NoTrial> {
    let main_epoch = access.epoch();
    match (address, access.version()) {
        (Address::App, AppVersion::Main) => Ok(Wanted::Main { epoch: main_epoch }),
        (Address::App, AppVersion::Wish(version)) => Ok(Wanted::Version(WantedVersion {
            version: version.clone(),
            epoch: main_epoch,
            is_trial: false,
            main_epoch,
        })),
        (Address::Try, _) => {
            let trial = access.trial_at(now).ok_or(NoTrial)?;
            Ok(Wanted::Version(WantedVersion {
                version: trial.version.clone(),
                epoch: trial.epoch,
                is_trial: true,
                main_epoch,
            }))
        }
    }
}

impl WantedVersion {
    /// `live` is the live release. A version that cannot start gives way to its main app.
    pub fn destination(
        &self,
        person: &PersonId,
        facts: VersionFacts,
        live: &ReleaseId,
    ) -> Destination {
        if facts.cannot_start {
            return Destination {
                serves: Serves::Everyone {
                    release: live.clone(),
                },
                epoch: self.main_epoch,
                notice: Some(Notice::VersionCannotStart),
            };
        }
        let version = self.version.clone();
        let serves = if facts.is_shared && !self.is_trial {
            Serves::Shared { version }
        } else {
            Serves::Private {
                version,
                person: person.clone(),
                epoch: self.epoch,
            }
        };
        Destination {
            serves,
            epoch: self.epoch,
            notice: None,
        }
    }
}
