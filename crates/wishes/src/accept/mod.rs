//! Second half of a wish: clean point, trial, yes or no.
//!
//! The person's row in the live database alone says how a wish stands. The ledger and the machines
//! follow it.

#[cfg(test)]
mod tests;

use crate::build::{Builder, NotNoticed};
use std::sync::Arc;
use yours_core::ids::{PersonId, VersionId};
use yours_core::operation::Runner;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::Workspace;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::serves::AppVersion;
use yours_core::time::Time;

/// All that the trials work with.
pub struct Ports {
    pub fleet: Arc<dyn Fleet>,
    pub workspace: Arc<dyn Workspace>,
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub clock: Arc<dyn Clock>,
    /// The one of the whole program, or two could work on the same wish.
    pub runner: Arc<Runner>,
}

/// How a wish stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stands {
    Trying(Box<Trying>),
    /// "This is your app now. You can go back at any time."
    Accepted,
    /// "This trial is over. Your app is as it was before."
    Ended,
}

/// All that the page shows before a yes. The last three come from `Checked`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trying {
    pub wish: VersionId,
    pub until: Time,
    pub says: String,
    pub not_noticed: Vec<NotNoticed>,
    pub not_looked_at: Vec<u8>,
}

/// The text is what the person reads. `why` is for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// Also for somebody else's wish.
    #[error("there is no such wish")]
    NoSuchWish,
    #[error("Your app has changed since you made this wish. Please ask again.")]
    Changed,
    /// Also while that one is only being prepared. This wish can be tried later.
    #[error("You are trying another wish. Say yes or no to it first.")]
    OtherTrial,
    #[error("We can't finish this wish. The owner of the app has to look at it.")]
    Owner { why: String },
    #[error("One moment, we are updating. Please try again.")]
    Updating,
    /// The trial goes on.
    #[error("You saved too much with this wish. Delete something, then say yes again.")]
    TooManyRecords,
    /// Our own side is in trouble. `Trials::tidy` goes on with it.
    #[error("We can't do this right now. We will try again.")]
    Later { why: String },
}

/// Lets people try their checked versions, and keep them or not. The program has only one of these: it
/// sees to it that each person starts one wish at a time.
pub struct Trials {
    #[expect(dead_code)] // Until the code is written.
    ports: Ports,
    #[expect(dead_code)]
    builder: Arc<Builder>,
}

impl Trials {
    pub fn new(ports: Ports, builder: Arc<Builder>) -> Self {
        Self { ports, builder }
    }

    /// "Try it". It takes seconds and needs a task of its own, like `Builder::start`. A second click
    /// gives the same answer.
    pub async fn start(&self, _: &PersonId, _: &VersionId) -> Result<Stands, Problem> {
        Err(not_written())
    }

    /// What the person tries now, for our pages.
    pub async fn trying(&self, _: &PersonId) -> Result<Option<Trying>, Problem> {
        Err(not_written())
    }

    pub async fn yes(&self, _: &PersonId, _: &VersionId) -> Result<Stands, Problem> {
        Err(not_written())
    }

    pub async fn no(&self, _: &PersonId, _: &VersionId) -> Result<Stands, Problem> {
        Err(not_written())
    }

    /// Takes a yes back: to the main app, or to another version that they accepted. It removes
    /// nothing, so they can return.
    pub async fn go_to(&self, _: &PersonId, _: &AppVersion) -> Result<(), Problem> {
        Err(not_written())
    }

    /// `control` calls it at its start, before the first request, and then every minute. An update calls
    /// it once more, after it has closed the gate and before it reads the rows. Otherwise it could hide a
    /// yes that the ledger doesn't know yet. While the gate is closed, this only writes down such a yes,
    /// because everybody waits.
    pub async fn tidy(&self) -> Result<(), Problem> {
        Err(not_written())
    }
}

fn not_written() -> Problem {
    let why = "not written yet".to_owned();
    Problem::Later { why }
}
