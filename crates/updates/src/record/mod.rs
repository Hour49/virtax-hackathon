//! The recorder: plays the same journeys in five worlds, and gives what it saw to the comparison (spec 05,
//! "Who makes the recordings"). It decides nothing about a page itself.

use crate::compare::{CompareInput, Comparison};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::journey::{Journey, JourneyId};
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{Compared, FourWay, Worlds};
use yours_core::ports::versions::{CheckError, Observations};

/// The journey that is made from the check of the wish. No other one may have this ID.
pub const FROM_THE_CHECK: &str = "check";

pub struct Outside {
    pub observations: Arc<dyn Observations>,
    pub clock: Arc<dyn Clock>,
    /// `compare::compare`. It has no input or output, so it is no port.
    pub compare: fn(&CompareInput) -> Comparison,
}

/// What the owner wrote down about the app. None of it comes from a version.
#[derive(Debug, Clone, Default)]
pub struct AppFacts {
    /// Played after the one from the check, in this order.
    pub journeys: Vec<Journey>,
    /// As in `CompareInput`.
    pub shared_parts: Vec<String>,
    /// As in `CompareInput`.
    pub known_pages: BTreeSet<String>,
}

/// So that a hostile version can't keep an update busy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// In all journeys together.
    pub steps: usize,
    /// No request begins after it.
    pub time: Duration,
    /// Pages and style files, for each world.
    pub bytes: usize,
    /// Style files of one page, with the imported ones.
    pub styles: usize,
}

impl Default for Limits {
    /// Starting values.
    fn default() -> Self {
        Self {
            steps: 400,
            time: Duration::from_mins(10),
            bytes: 32 * 1024 * 1024,
            styles: 20,
        }
    }
}

/// A journey of the owner can't be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BadJourney {
    /// Otherwise one step would hide another.
    #[error("two journeys have the ID {0}")]
    IdTwice(JourneyId),
    #[error("a scene of the journey {0} does not start with `open`")]
    NotOpened(JourneyId),
    /// It belongs into a copy of their own.
    #[error("the journey {0} is one of a real person")]
    OfAPerson(JourneyId),
}

pub struct Recorder {
    _outside: Outside,
    _app: AppFacts,
    _limits: Limits,
}

impl Recorder {
    pub fn new(_: Outside, _: AppFacts, _: Limits) -> Result<Self, BadJourney> {
        not_built()
    }

    /// What the comparison gets. After an `Err` nobody knows anything about the version, and it is not its
    /// fault.
    pub async fn record(&self, _: &Worlds<'_>) -> Result<CompareInput, CheckError> {
        not_built()
    }
}

impl FourWay for Recorder {
    fn compare<'a>(&'a self, _: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        not_built()
    }
}

/// What the run hears. The place in `failure` goes to the AI and into the log.
pub fn compared(_: &CompareInput, _: &Comparison) -> Result<Compared, CheckError> {
    not_built()
}

/// Goes away with the first real code.
#[allow(clippy::panic)]
fn not_built<T>() -> T {
    panic!("the recorder is not built yet")
}
