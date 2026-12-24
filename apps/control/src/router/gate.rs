//! Admission and draining share one short critical section, so closing cannot miss a new page.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

struct State {
    closed: bool,
    /// The time of the running saves is over. Only while it is closed.
    saves_are_over: bool,
    running: usize,
    waiting: usize,
}

pub(super) struct Gate {
    state: Mutex<State>,
    changed: watch::Sender<()>,
}

#[derive(Debug, thiserror::Error)]
#[error("the page gate is full or did not open in time")]
pub(super) struct Updating;

pub(super) struct Running<'a>(&'a Gate);
struct Waiting<'a>(&'a Gate);

impl Gate {
    pub fn new(closed: bool) -> Self {
        Self {
            state: Mutex::new(State {
                closed,
                saves_are_over: false,
                running: 0,
                waiting: 0,
            }),
            changed: watch::channel(()).0,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn enter(&self, places: usize, time: Duration) -> Result<Running<'_>, Updating> {
        let mut changes = self.changed.subscribe();
        let _waiting = {
            let mut state = self.state();
            if !state.closed {
                state.running += 1;
                return Ok(Running(self));
            }
            if state.waiting >= places {
                return Err(Updating);
            }
            state.waiting += 1;
            Waiting(self)
        };
        let wait = async {
            loop {
                {
                    let mut state = self.state();
                    if !state.closed {
                        state.running += 1;
                        return Ok(Running(self));
                    }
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
        self.when(|state| state.running == 0).await;
    }

    async fn when(&self, fits: impl Fn(&State) -> bool) {
        let mut changes = self.changed.subscribe();
        // The sender lives as long as this gate, so there is always a next change.
        while !fits(&self.state()) && changes.changed().await.is_ok() {}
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
        self.0.when(|state| state.closed).await;
    }

    /// A save has to end then, and close its pass first.
    pub async fn save_is_over(&self) {
        self.0.when(|state| state.saves_are_over).await;
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.state().running -= 1;
        self.0.changed.send_replace(());
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.state().waiting -= 1;
    }
}
