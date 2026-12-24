//! Background work: started again after an error or a panic, and stopped cleanly.
//!
//! Waiting uses tokio's time, so that a test can hold it.

use super::NOT_BUILT;
use super::settings::Restarts;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use yours_core::Answer;
use yours_core::ports::live::{Job, LiveStore, ReleaseState};

/// Work that goes on next to the requests, such as removing old machines.
pub trait Work: Send + Sync {
    fn name(&self) -> &'static str;

    /// Goes on until its work is done or `stop` is asked for. It may be dropped at any `await` when
    /// a stop takes too long, and starts from the beginning after an error or a panic.
    fn run<'a>(&'a self, stop: Stop) -> Answer<'a, (), WorkError>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{why}")]
pub struct WorkError {
    pub why: String,
}

/// Tells work that it has to end.
#[derive(Debug, Clone)]
pub struct Stop(watch::Receiver<bool>);

impl Stop {
    /// Send `true` to ask for the stop. A dropped sender asks for it too.
    pub fn new() -> (watch::Sender<bool>, Self) {
        let (sender, receiver) = watch::channel(false);
        (sender, Self(receiver))
    }

    pub fn is_asked(&self) -> bool {
        *self.0.borrow() || self.0.has_changed().is_err()
    }

    /// Done as soon as the stop is asked for.
    pub async fn asked(&mut self) {
        // An error means that the sender is gone.
        let _ = self.0.wait_for(|asked| *asked).await;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkState {
    Running,
    /// It ended by itself, without an error.
    Done,
    /// It failed more often than `Restarts` allows, and is not started again. The rest goes on.
    GaveUp,
}

/// The pause before work is started again, so that a quick failure does not keep a processor busy.
pub const PAUSE: Duration = Duration::from_secs(1);

/// All the work that runs.
pub struct Background {
    _private: (),
}

impl Background {
    /// Needs a tokio runtime.
    pub fn start(_work: Vec<Arc<dyn Work>>, _restarts: Restarts) -> Self {
        Self { _private: () }
    }

    /// In the order in which the work was given.
    pub fn states(&self) -> Vec<(&'static str, WorkState)> {
        Vec::new()
    }

    /// Asks everything to stop at once, and starts nothing again. After `limit` the rest is dropped:
    /// the answer names it.
    pub async fn stop(self, _limit: Duration) -> Vec<&'static str> {
        vec![NOT_BUILT]
    }
}

/// Knows how to do one kind of job.
pub trait JobKind: Send + Sync {
    fn kind(&self) -> &'static str;

    /// Must bear being done twice: after a crash we don't know how far it came.
    fn run<'a>(&'a self, job: &'a Job) -> Answer<'a, (), WorkError>;
}

/// Does the jobs that wait in the live database, oldest first and one at a time. They stay there
/// until they are done, so a restart goes on with them. A job that fails, or of a kind that nobody
/// knows, waits and does not hold up the others. While the gate is closed, none is started.
pub struct Jobs {
    _live: Arc<dyn LiveStore>,
    _release: Arc<dyn ReleaseState>,
    _kinds: Vec<Arc<dyn JobKind>>,
}

impl Jobs {
    /// How often it looks for jobs.
    pub const EVERY: Duration = Duration::from_secs(5);

    pub fn new(
        live: Arc<dyn LiveStore>,
        release: Arc<dyn ReleaseState>,
        kinds: Vec<Arc<dyn JobKind>>,
    ) -> Self {
        Self {
            _live: live,
            _release: release,
            _kinds: kinds,
        }
    }
}

impl Work for Jobs {
    fn name(&self) -> &'static str {
        "jobs"
    }

    fn run<'a>(&'a self, _: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async {
            Err(WorkError {
                why: NOT_BUILT.to_owned(),
            })
        })
    }
}
