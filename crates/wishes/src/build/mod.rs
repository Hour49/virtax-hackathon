//! First half of a wish: sort it, ask the AI, test the check, apply, repair.

mod app;
mod question;
mod rebuild;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use yours_core::operation::Runner;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{Dialer, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::model::Model;
use yours_core::ports::system::Clock;
use yours_core::ports::versions::Checks;

/// All that the builder works with.
pub struct Ports {
    pub model: Arc<dyn Model>,
    pub checks: Arc<dyn Checks>,
    pub fleet: Arc<dyn Fleet>,
    pub workspace: Arc<dyn Workspace>,
    pub dialer: Arc<dyn Dialer>,
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub clock: Arc<dyn Clock>,
    /// The one of the whole program, or two could work on the same wish.
    pub runner: Arc<Runner>,
}

/// A wish keeps the ones that it began with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub model: String,
    pub max_answer_tokens: u32,
}

/// Makes a checked version from a sentence.
pub struct Builder {
    ports: Ports,
    settings: Settings,
    /// The test school as the AI gets it.
    school: String,
}

/// Why an answer cannot be used, for the AI's next try. Or why an app cannot, for the owner.
#[derive(Debug, PartialEq)]
struct NotUsable(String);

impl Builder {
    /// Reads the test school and the names that the app keeps. Both are built in.
    pub fn new(ports: Ports, settings: Settings) -> Result<Self, serde_json::Error> {
        let school = question::school()?;
        Ok(Self {
            ports,
            settings,
            school,
        })
    }
}
