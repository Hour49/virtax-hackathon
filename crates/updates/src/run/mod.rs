//! The whole update, from the copy to the clearing up (spec 05, "The run").
//!
//! `Updates::go_on` does one piece of work and says how it stands. Its only state is the update's row in
//! the ledger, so a restart goes on where the last program ended. What each piece writes down before it
//! acts is in the spec.
//!
//! **Rules that hold in every piece:**
//! - Before the switch, live people notice nothing but the short pause of the copy.
//! - `plan::work` says what comes next. The run never decides itself that something has passed.
//! - A try and a round of tests are stored before they begin.
//! - "We don't know" is never a pass, and never costs a try. The rounds have a limit.
//! - A failure of our own costs nobody their version: its round is given back before `go_on` answers.
//! - Only the live database says which release is live. The run asks it before every switch.

use crate::copy::Copier;
use crate::pause::OnePause;
use crate::plan::{Refused, TreeError};
use crate::switch::Switcher;
use std::sync::Arc;
use yours_core::ids::{BuildHash, PersonId, ReleaseId, UpdateId, VersionId};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{LiveStore, ReleaseState, StoreError};
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::updates::{
    BuildAgain, FourWay, OldWithNew, RecordsOfPeople, ReleaseError, Releases,
};
use yours_core::ports::versions::Checks;

/// What the run works with. The copier and the switcher share one `OnePause`.
#[derive(Clone)]
pub struct Parts {
    pub ledger: Arc<dyn Ledger>,
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub fleet: Arc<dyn Fleet>,
    pub releases: Arc<dyn Releases>,
    pub build: Arc<dyn BuildAgain>,
    pub checks: Arc<dyn Checks>,
    pub four_way: Arc<dyn FourWay>,
    pub records: Arc<dyn RecordsOfPeople>,
    pub old_with_new: Arc<dyn OldWithNew>,
    pub copier: Arc<Copier>,
    pub switcher: Arc<Switcher>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

/// How an update stands after one piece of work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Now {
    /// No update is going on.
    NoUpdate,
    /// Call `go_on` again.
    GoOn,
    /// Everything else is done. It goes on after `owner_says` for each of them, or after
    /// `go_without_the_owner`.
    WaitsForOwner(Vec<Question>),
    /// Our own failure, or the platform's. Nothing was decided. Call `go_on` again later.
    NotNow { why: String },
    /// Nothing of its tests is left, and another update may begin.
    Over { update: UpdateId, how: How },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum How {
    /// The new release is live.
    Switched,
    /// Nobody was moved.
    Stopped { why: String },
}

/// A page of the wish looks different, and all else fits. The owner sees both side by side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The one that people use now.
    pub version: VersionId,
    pub new: VersionId,
    pub build: BuildHash,
}

/// Whoever asks makes sure before that `by` is the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerSays {
    /// As in the question.
    pub version: VersionId,
    pub build: BuildHash,
    pub by: PersonId,
    pub is_fine: bool,
}

/// No update has begun.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotBegun {
    /// Another call is working. Try again.
    #[error("another call is working on an update")]
    Busy,
    #[error("the update {0} is not cleared up yet")]
    OtherUpdate(UpdateId),
    #[error("this release is live already")]
    AlreadyLive,
    #[error(transparent)]
    Release(#[from] ReleaseError),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotDone {
    /// A piece of work is running. Try again when it is over.
    #[error("another call is working on the update")]
    Busy,
    #[error("no update is going on")]
    NoUpdate,
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Versions(#[from] TreeError),
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Something that was cut off could not be ended. Call it again before anybody is let in.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("an update that was cut off is not ended yet: {why}")]
pub struct NotRecovered {
    pub why: String,
}

/// Use one for the whole program.
pub struct Updates {
    #[expect(dead_code, reason = "the run is not built yet")]
    parts: Parts,
    /// One call works at a time.
    #[expect(dead_code, reason = "the run is not built yet")]
    busy: OnePause,
}

fn not_built() -> String {
    "not built yet".to_owned()
}

impl Updates {
    pub fn new(parts: Parts) -> Self {
        Self {
            parts,
            busy: OnePause::default(),
        }
    }

    /// Writes down that the live release is to be replaced by this one. Nothing else happens before
    /// `go_on`. The release has to be readable, and no other update may be there that is not cleared up.
    pub async fn begin(&self, _to: &ReleaseId) -> Result<UpdateId, NotBegun> {
        Err(ReleaseError::Failed { why: not_built() }.into())
    }

    /// For every start of the program, before anybody is let in: the router's gate is closed then, and
    /// opens here. It ends a copy and a switch that were cut off, in this order, and removes the test
    /// worlds of the update that is going on. It goes on with nothing.
    pub async fn recover(&self) -> Result<(), NotRecovered> {
        Err(NotRecovered { why: not_built() })
    }

    /// Does one piece of work, and first what `recover` does. Dropping the future is the same as a crash.
    /// While another call is working, the answer is `NotNow`.
    pub async fn go_on(&self) -> Now {
        Now::NotNow { why: not_built() }
    }

    /// The owner's answer to a question. A "no" makes this try fail, and the next one gets the reason. It
    /// may be changed until the tests are over.
    pub async fn owner_says(&self, _answer: &OwnerSays) -> Result<(), NotDone> {
        Err(LedgerError::Failed { why: not_built() }.into())
    }

    /// The owner does not want to answer now. The people of these versions stay on the old one if it is
    /// safe, and otherwise get the main app. It is refused while tests are still going on.
    pub async fn go_without_the_owner(&self) -> Result<(), NotDone> {
        Err(LedgerError::Failed { why: not_built() }.into())
    }

    /// The owner calls the update off, as long as the switch has not begun. `go_on` clears up after it.
    pub async fn stop(&self, _why: &str) -> Result<(), NotDone> {
        Err(LedgerError::Failed { why: not_built() }.into())
    }
}
