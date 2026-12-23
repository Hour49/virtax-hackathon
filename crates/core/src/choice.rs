//! Which machine answers a person (spec 03, "Which machine answers?").

use crate::access::PersonAccess;
use crate::ids::{Epoch, PersonId, ReleaseId, VersionId};
use crate::serves::{AppVersion, Serves};
use crate::time::Time;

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the person is not trying a version, or the time is up")]
pub struct NoTrial;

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
