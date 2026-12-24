//! Admission and draining share one short critical section, so closing cannot miss a new page.
//!
//! A switch closes the gate for everybody, and a copy holds only the saves. Each has a flag of its own, so
//! neither can end what the other one began.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

struct State {
    closed: bool,
    /// The time of the running saves is over. Only while it is closed.
    saves_are_over: bool,
    holds_saves: bool,
    running_views: usize,
    running_saves: usize,
    waiting: usize,
}

/// What a request can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    View,
    Save,
}

impl State {
    fn running(&mut self, kind: Kind) -> &mut usize {
        match kind {
            Kind::View => &mut self.running_views,
            Kind::Save => &mut self.running_saves,
        }
    }

    /// Counts it as running, if it may go on now.
    fn lets_in(&mut self, kind: Kind) -> bool {
        let may_go_on = !self.closed && !(self.holds_saves && kind == Kind::Save);
        if may_go_on {
            *self.running(kind) += 1;
        }
        may_go_on
    }
}

pub(super) struct Gate {
    state: Mutex<State>,
    changed: watch::Sender<()>,
}

#[derive(Debug, thiserror::Error)]
#[error("the page gate is full or did not open in time")]
pub(super) struct Updating;

pub(super) struct Running<'a> {
    gate: &'a Gate,
    kind: Kind,
}
struct Waiting<'a>(&'a Gate);

impl Gate {
    pub fn new(closed: bool) -> Self {
        Self {
            state: Mutex::new(State {
                closed,
                saves_are_over: false,
                holds_saves: false,
                running_views: 0,
                running_saves: 0,
                waiting: 0,
            }),
            changed: watch::channel(()).0,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn enter(
        &self,
        kind: Kind,
        places: usize,
        time: Duration,
    ) -> Result<Running<'_>, Updating> {
        let running = || Running { gate: self, kind };
        let mut changes = self.changed.subscribe();
        let _waiting = {
            let mut state = self.state();
            if state.lets_in(kind) {
                return Ok(running());
            }
            if state.waiting >= places {
                return Err(Updating);
            }
            state.waiting += 1;
            Waiting(self)
        };
        let wait = async {
            loop {
                if self.state().lets_in(kind) {
                    return Ok(running());
                }
                changes.changed().await.map_err(|_| Updating)?;
            }
        };
        tokio::time::timeout(time, wait)
            .await
            .map_err(|_| Updating)?
    }

    /// Page views end by themselves when they see it, and saves when their time is over. So this ends
    /// soon after `save_time`, whatever an app does.
    pub async fn close(&self, save_time: Duration) {
        self.state().closed = true;
        self.changed.send_replace(());
        if tokio::time::timeout(save_time, self.is_empty())
            .await
            .is_err()
        {
            self.state().saves_are_over = true;
            self.changed.send_replace(());
            self.is_empty().await;
        }
    }

    async fn is_empty(&self) {
        self.when(|state| state.running_views == 0 && state.running_saves == 0)
            .await;
    }

    async fn when(&self, fits: impl Fn(&State) -> bool) {
        let mut changes = self.changed.subscribe();
        // The sender lives as long as this gate, so there is always a next change.
        while !fits(&self.state()) && changes.changed().await.is_ok() {}
    }

    /// Whoever still saves after `time` goes on. The database refuses it then.
    pub async fn hold_saves(&self, time: Duration) {
        self.state().holds_saves = true;
        let are_done = self.when(|state| state.running_saves == 0);
        let _ = tokio::time::timeout(time, are_done).await;
    }

    pub fn let_saves_go(&self) {
        self.state().holds_saves = false;
        self.changed.send_replace(());
    }

    pub fn is_closed(&self) -> bool {
        self.state().closed
    }

    pub fn open(&self) {
        {
            let mut state = self.state();
            state.closed = false;
            state.saves_are_over = false;
        }
        self.changed.send_replace(());
    }
}

impl Running<'_> {
    /// A page view has to end then. It cannot save, so nothing is lost.
    pub async fn view_is_over(&self) {
        self.gate.when(|state| state.closed).await;
    }

    /// A save has to end then, and close its pass first.
    pub async fn save_is_over(&self) {
        self.gate.when(|state| state.saves_are_over).await;
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self.gate.state().running(self.kind) -= 1;
        self.gate.changed.send_replace(());
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.state().waiting -= 1;
    }
}
