//! Which machine answers a person (spec 03, "Which machine answers?").

use crate::access::PersonAccess;
use crate::ids::{Epoch, PersonId, ReleaseId, VersionId};
use crate::serves::{AppVersion, Serves};
use crate::sharing::SharedWish;
use crate::time::Time;
use crate::version::{
    Build, OldVersionSafety, UpdateRecord, UpdateState, VersionRecord, WishState,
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
    /// "The app was updated, and your version could not come along. ..."
    VersionLeftBehind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the person is not trying a version, or the time is up")]
pub struct NoTrial;

/// What a person has to know on the main app after the update that made this release live: their version
/// was not carried over, so the update brought them here. As soon as they choose something themselves,
/// they get a new epoch, and the notice is over.
pub fn after_the_update(
    person: &PersonId,
    access: &PersonAccess,
    live: &ReleaseId,
    updates: &[UpdateRecord],
) -> Option<Notice> {
    let brought_here = |update: &UpdateRecord| {
        let before = update.used_before.get(person);
        update.state == UpdateState::Done
            && update.to == *live
            && before.and_then(|before| before.last_epoch.next().ok()) == Some(access.epoch())
    };
    let is_on_main = *access.version() == AppVersion::Main;
    let is_left = is_on_main && updates.iter().any(brought_here);
    is_left.then_some(Notice::VersionLeftBehind)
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
/// to try the shared version first. It needs no approval: without one, they get a fork of their own.
pub fn may_return(
    person: &PersonId,
    version: &VersionRecord,
    shared: Option<&SharedWish>,
    updates: &[UpdateRecord],
) -> Result<(), NoReturn> {
    let joined = shared
        .is_some_and(|shared| shared.family == version.family && shared.joined.contains(person));
    if version.author != *person && !joined {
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
