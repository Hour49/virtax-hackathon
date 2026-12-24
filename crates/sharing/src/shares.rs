//! Naming wishes, comparing them, the factory, approving and taking back (spec 06, "Carrying it out").
//!
//! Everything that takes more than one write is an operation in the ledger. So after a crash at any moment it
//! goes on, or it is taken back, and no shared machine ever runs without an approval.

use crate::alike::{Alike, NotNamed, Run};
use crate::approval::{Click, NotApproved, NotTakenBack};
use crate::factory::NotNow;
use std::collections::BTreeMap;
use std::sync::Arc;
use yours_core::ids::{FamilyId, PersonId, VersionId};
use yours_core::operation::Runner;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::sharing::Factory;
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::versions::Checks;
use yours_core::sharing::{Outcome, SharedWish};
use yours_core::version::{Approval, Sharing, VersionRecord};

/// How long one check may take, in seconds. After that the run is unsure (starting value).
pub const LONGEST_RUN: u64 = 120;

/// All that sharing works with.
pub struct Ports {
    pub fleet: Arc<dyn Fleet>,
    pub checks: Arc<dyn Checks>,
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub factory: Arc<dyn Factory>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// The one of the whole program.
    pub runner: Arc<Runner>,
}

/// What the runs of some wishes showed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub alike: Alike,
    /// Every run, also those of an earlier comparison of the same wishes.
    pub found: BTreeMap<Run, Outcome>,
}

/// One shared wish, for the owner's page.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub wish: SharedWish,
    pub version: VersionRecord,
    /// What `approval::stands` says, and not what the row says.
    pub stands: Sharing,
    /// The one of this build, also when it was taken back.
    pub approval: Option<Approval>,
}

/// The text is what the owner reads. `why` is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error(transparent)]
    NotNamed(#[from] NotNamed),
    #[error(transparent)]
    NotApproved(#[from] NotApproved),
    #[error(transparent)]
    NotTakenBack(#[from] NotTakenBack),
    #[error(transparent)]
    NotNow(#[from] NotNow),
    #[error("only the owner of the app can do this")]
    NotAnOwner,
    #[error("there is no such wish")]
    NoSuchWish,
    /// Something else about sharing is going on, or was cut off and `tidy` has not ended it yet.
    #[error("One moment, something else is still running. Please try again.")]
    Busy,
    #[error("The app is being updated. Please try again when that is over.")]
    Updating,
    /// Our own side is in trouble. What the ledger has goes on by itself, and everything else is forgotten.
    #[error("We can't do this right now. Please try again in a minute.")]
    Later { why: String },
}

/// Carries out what the owner decides. The program has only one of these.
///
/// Each call may be dropped at any moment. That is like a crash.
pub struct Shares {
    _ports: Ports,
    _owners: Vec<PersonId>,
}

impl Shares {
    /// `owners` is the setting.
    pub fn new(ports: Ports, owners: Vec<PersonId>) -> Self {
        Self {
            _ports: ports,
            _owners: owners,
        }
    }

    /// The owner says that these wishes are alike. It runs every version against every check, picks one if it
    /// can, and makes it a candidate. It takes minutes and needs a task of its own.
    ///
    /// The same wishes in the same order again: if the answer was `NotKnown`, the runs that it named are made
    /// again, and no other. Otherwise it gives the old answer, also when the version has been picked already.
    ///
    /// Only one comparison or visit to the factory at a time: each takes the room of whole machines.
    pub async fn compare(
        &self,
        _by: &PersonId,
        _wishes: &[VersionId],
    ) -> Result<Compared, Problem> {
        super::not_built()
    }

    /// What the last comparison of these wishes in this order showed. `None`: there was none, or it is not
    /// over. It only reads.
    pub async fn compared(&self, _wishes: &[VersionId]) -> Result<Option<Compared>, Problem> {
        super::not_built()
    }

    /// The owner sends a version into the factory again. The first time, `tidy` does it. The answer says where
    /// the version stands after that.
    pub async fn inspect(&self, _by: &PersonId, _family: &FamilyId) -> Result<Sharing, Problem> {
        super::not_built()
    }

    /// After an `Ok`, everybody who uses the version comes to its shared machine with their next page.
    pub async fn approve(&self, _click: &Click, _family: &FamilyId) -> Result<(), Problem> {
        super::not_built()
    }

    /// One write. The version is `OwnerRefused` after it.
    pub async fn refuse(&self, _click: &Click, _family: &FamilyId) -> Result<(), Problem> {
        super::not_built()
    }

    /// After an `Ok`, the approval has ended for good, and nobody comes to a shared machine of this build any
    /// more. The machine itself can take longer to go away: then `tidy` goes on with that. The click names the
    /// build, so this needs no family.
    pub async fn take_back(&self, _click: &Click) -> Result<(), Problem> {
        super::not_built()
    }

    /// Every shared wish that has a current version, oldest first. It only reads.
    pub async fn all(&self) -> Result<Vec<Shown>, Problem> {
        super::not_built()
    }

    /// `control` calls it in the background, right after its start and then every minute. In this order:
    ///
    /// 1. It ends each operation of sharing that was cut off or had to wait.
    /// 2. A version whose row says `Shared` without an approval for its build becomes `OwnerRefused`, so that an
    ///    update doesn't offer it again.
    /// 3. It sends the oldest candidate into the factory, one in each call. Not while an update is open.
    ///
    /// Trouble with one does not stop the others. An error says that something has to wait for the next call.
    /// What another call works on right now is no trouble.
    pub async fn tidy(&self) -> Result<(), Problem> {
        super::not_built()
    }
}
