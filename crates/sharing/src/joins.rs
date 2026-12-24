//! Trying a shared version, and saying yes or no to it (spec 06, "Joining").
//!
//! Each answer is one write to the person's row, so nothing here can be left half done. The ledger learns from
//! the rows who joined: `Trials` of `crates/wishes` writes that down, as it does for every other yes.

use crate::joining::{NotOffered, Offer, Records};
use std::sync::Arc;
use yours_core::ids::{Epoch, PersonId, VersionId};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::time::Time;

/// How long a trial lasts, in seconds: as long as one of an own wish (starting value).
pub const LONGEST_TRIAL: u64 = 7 * 24 * 3600;

/// All that joining works with. It starts no machine: the router does, with the first page.
pub struct Ports {
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub clock: Arc<dyn Clock>,
}

/// All that the page shows before a yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trying {
    pub version: VersionId,
    /// The page sends it back with the answer, so that an old page can't answer a later trial.
    pub epoch: Epoch,
    pub until: Time,
    pub records: Records,
}

/// How a trial stands after an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// They use the shared version now.
    Joined,
    /// The trial is over, and their app is as it was before.
    Ended,
}

/// The text is what the person reads. `why` is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("there is no such version")]
    NoSuchVersion,
    #[error(transparent)]
    NotOffered(#[from] NotOffered),
    #[error("You are trying another version. Say yes or no to it first.")]
    OtherTrial,
    /// The trial goes on.
    #[error("You saved too much with this version. Delete something, then say yes again.")]
    TooManyRecords,
    /// Our own side is in trouble. A second click finds out what became of the first one.
    #[error("We can't do this right now. Please try again in a minute.")]
    Later { why: String },
}

/// Lets people try a shared version, and join it or not. It keeps nothing in memory.
///
/// Each call may be dropped at any moment. That is like a crash.
pub struct Joins {
    _ports: Ports,
}

impl Joins {
    pub fn new(ports: Ports) -> Self {
        Self { _ports: ports }
    }

    /// Every shared version that this person could try now, for their page. It only reads.
    pub async fn offers(&self, _person: &PersonId) -> Result<Vec<Offer>, Problem> {
        super::not_built()
    }

    /// "Try it". If they are trying it already, that trial goes on.
    ///
    /// An update or an owner's no can come between the look and the start. So when the trial has begun, it
    /// looks again, and ends the trial if the version is not offered any more.
    pub async fn start(&self, _person: &PersonId, _version: &VersionId) -> Result<Trying, Problem> {
        super::not_built()
    }

    /// What this person tries now, if it is a shared version. It only reads.
    pub async fn trying(&self, _person: &PersonId) -> Result<Option<Trying>, Problem> {
        super::not_built()
    }

    /// The first answer counts, and a yes after the time counts as none. If the version is not offered any
    /// more, a yes is refused with the reason. The trial goes on, and a no ends it.
    ///
    /// `Joined` means that the ledger knows it, too.
    pub async fn yes(
        &self,
        _person: &PersonId,
        _version: &VersionId,
        _epoch: Epoch,
    ) -> Result<Stands, Problem> {
        super::not_built()
    }

    pub async fn no(
        &self,
        _person: &PersonId,
        _version: &VersionId,
        _epoch: Epoch,
    ) -> Result<Stands, Problem> {
        super::not_built()
    }
}
