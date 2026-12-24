//! What goes on with the wishes while nobody looks. **No page request ever works on a wish,** so a closed tab
//! stops nothing. Waiting uses tokio's time, so that a test can hold it.

use crate::shell::work::{Stop, Work, WorkError};
use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::ids::VersionId;
use yours_core::ports::ledger::Ledger;
use yours_wishes::accept::Trials;
use yours_wishes::build::Builder;

/// Works on the open wishes, the oldest first and `at_once` of them at the same time. A wish that passed its
/// test gets its trial at once, also when the program ended in between.
///
/// When our own side is in trouble with a wish, or something panics, that wish waits: `PAUSE`, then twice as
/// long each time, and `LONGEST` at most. It holds up nobody. The pauses are only in memory: after a restart,
/// everything is tried at once. At a stop it drops what runs, and that is as safe as a crash.
///
/// **What it may log about trouble:** a warning with the ID of the wish and the kind of the trouble, so that
/// whoever runs this can see which wish waits. Never `why` or the text of an error, and never the `Debug` of a
/// `Problem`, a `Stands` or a `Trying`: they can repeat what the AI wrote, or a row.
pub struct Wishing {
    _parts: Parts,
}

pub struct Parts {
    pub builder: Arc<Builder>,
    pub trials: Arc<Trials>,
    /// For the author of a wish, and for those that passed their test and have no trial.
    pub ledger: Arc<dyn Ledger>,
    pub at_once: usize,
}

impl Wishing {
    pub const PAUSE: Duration = Duration::from_secs(5);
    pub const LONGEST: Duration = Duration::from_secs(5 * 60);

    pub fn new(parts: Parts) -> Self {
        Self { _parts: parts }
    }

    /// A wish was taken. It is looked at now.
    pub fn wake(&self) {}

    /// Our own side was in trouble with this wish, and it waits for the next try.
    pub fn waits(&self, _wish: &VersionId) -> bool {
        false
    }
}

impl Work for Wishing {
    fn name(&self) -> &'static str {
        "wishing"
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        // Not written yet.
        Box::pin(async move {
            stop.asked().await;
            Ok(())
        })
    }
}

/// Ends the trials whose time is up, and whatever a crash left of a trial or a yes (`Trials::tidy`): at once when
/// the program starts, and then every minute. After an error it logs a warning with its name and the kind of the
/// trouble, by the rule of `Wishing`.
///
/// `mount` doesn't wait for it. It also goes on with every trial that was about to begin, and one machine that
/// doesn't answer would keep everybody out. `mount` only waits until each open yes is written down
/// (`OpenYeses`), and starts also when that fails.
pub struct Settling(pub Arc<Trials>);

impl Settling {
    /// The bar of the trial counts in minutes.
    pub const EVERY: Duration = Duration::from_secs(60);
}

impl Work for Settling {
    fn name(&self) -> &'static str {
        "settling"
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        // Not written yet.
        Box::pin(async move {
            stop.asked().await;
            Ok(())
        })
    }
}
