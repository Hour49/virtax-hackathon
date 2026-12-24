//! Background work: started again after an error or a panic, and stopped cleanly.
//!
//! Waiting uses tokio's time, so that a test can hold it.

use super::settings::Restarts;
use super::task::{Task, contain};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{Instant, sleep, timeout, timeout_at};
use yours_core::Answer;
use yours_core::ports::live::{Gate, Job, LiveStore, ReleaseState};
use yours_core::serves::World;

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
    /// It goes to the log: no key, no address of a person and no content.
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
    stop: watch::Sender<bool>,
    running: Vec<Running>,
}

struct Running {
    name: &'static str,
    state: watch::Receiver<WorkState>,
    task: Task<()>,
}

impl Background {
    pub fn start(work: Vec<Arc<dyn Work>>, restarts: Restarts) -> Self {
        let (sender, stop) = Stop::new();
        let running = work
            .into_iter()
            .map(|work| {
                let name = work.name();
                let (state, seen) = watch::channel(WorkState::Running);
                let task = Task(tokio::spawn(supervise(work, restarts, stop.clone(), state)));
                Running {
                    name,
                    state: seen,
                    task,
                }
            })
            .collect();
        Self {
            stop: sender,
            running,
        }
    }

    pub fn states(&self) -> Vec<(&'static str, WorkState)> {
        self.running
            .iter()
            .map(|one| (one.name, *one.state.borrow()))
            .collect()
    }

    pub(crate) fn ask_stop(&self) {
        self.stop.send_replace(true);
    }

    pub async fn stop(self, limit: Duration) -> Vec<&'static str> {
        self.ask_stop();
        self.finish(Instant::now() + limit).await
    }

    pub(crate) async fn finish(mut self, deadline: Instant) -> Vec<&'static str> {
        let mut cut_off = Vec::new();
        for running in &mut self.running {
            if timeout_at(deadline, &mut running.task.0).await.is_err() {
                cut_off.push(running.name);
                running.task.0.abort();
                let _ = (&mut running.task.0).await;
            }
        }
        cut_off
    }
}

async fn supervise(
    work: Arc<dyn Work>,
    restarts: Restarts,
    mut stop: Stop,
    state: watch::Sender<WorkState>,
) {
    let mut failures = VecDeque::new();
    while !stop.is_asked() {
        let why = match contain(async { work.run(stop.clone()).await }).await {
            Ok(Ok(())) => break,
            Ok(Err(error)) => error.why,
            Err(panicked) => panicked.to_string(),
        };
        if stop.is_asked() {
            break;
        }
        let now = Instant::now();
        while failures
            .front()
            .is_some_and(|then| now.duration_since(*then) >= restarts.within)
        {
            failures.pop_front();
        }
        if failures.len() >= restarts.most as usize {
            state.send_replace(WorkState::GaveUp);
            tracing::error!(work = work.name(), why, "background work given up");
            return;
        }
        failures.push_back(now);
        tracing::warn!(work = work.name(), why, "background work will restart");
        tokio::select! {
            biased;
            () = stop.asked() => break,
            () = sleep(PAUSE) => {}
        }
    }
    state.send_replace(WorkState::Done);
}

/// Knows how to do one kind of job.
pub trait JobKind: Send + Sync {
    fn kind(&self) -> &'static str;

    /// How long one job of this kind may take. Jobs run one at a time, so a job that never ends
    /// would hold up all others.
    fn limit(&self) -> Duration;

    /// Must bear being done twice, and being dropped at any `await` when the limit is over: after
    /// that or a crash we don't know how far it came.
    fn run<'a>(&'a self, job: &'a Job) -> Answer<'a, (), WorkError>;
}

/// Does the jobs that wait in the live database, oldest first and one at a time. They stay there
/// until they are done, so a restart goes on with them. A job that fails or takes longer than its
/// kind may, or of a kind that nobody knows, waits and does not hold up the others. While the gate
/// is closed, none is started.
pub struct Jobs {
    live: Arc<dyn LiveStore>,
    release: Arc<dyn ReleaseState>,
    kinds: Vec<Arc<dyn JobKind>>,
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
            live,
            release,
            kinds,
        }
    }
}

impl Work for Jobs {
    fn name(&self) -> &'static str {
        "jobs"
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            while !stop.is_asked() {
                if let Err(error) = self.scan(&stop).await {
                    tracing::warn!(work = "jobs", why = error.why, "job poll failed");
                }
                tokio::select! {
                    biased;
                    () = stop.asked() => break,
                    () = sleep(Self::EVERY) => {}
                }
            }
            Ok(())
        })
    }
}

impl Jobs {
    async fn gate_open(&self) -> Result<bool, WorkError> {
        self.release
            .gate(&World::Live)
            .await
            .map(|gate| gate == Gate::Open)
            .map_err(|_| WorkError {
                why: "job gate unavailable".into(),
            })
    }

    async fn scan(&self, stop: &Stop) -> Result<(), WorkError> {
        if !self.gate_open().await? {
            return Ok(());
        }
        let jobs = self.live.waiting_jobs().await.map_err(|_| WorkError {
            why: "job list unavailable".into(),
        })?;
        for job in jobs {
            if stop.is_asked() || !self.gate_open().await? || stop.is_asked() {
                break;
            }
            let Some(kind) = self.kinds.iter().find(|kind| kind.kind() == job.kind) else {
                continue;
            };
            // A panicking job remains queued, but cannot stop unrelated jobs in this scan.
            let why = match timeout(kind.limit(), contain(async { kind.run(&job).await })).await {
                Ok(Ok(Ok(()))) => {
                    if self.live.finish_job(&job.id).await.is_err() {
                        tracing::warn!(kind = kind.kind(), "job completion not recorded");
                    }
                    continue;
                }
                Ok(Ok(Err(error))) => error.why,
                Ok(Err(panicked)) => panicked.to_string(),
                Err(_) => "over its time limit".into(),
            };
            tracing::warn!(kind = kind.kind(), why, "job will wait for the next poll");
        }
        Ok(())
    }
}
