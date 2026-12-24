//! Admission and draining share one short critical section, so closing cannot miss a new page.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::watch;

struct State {
    closed: bool,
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

    pub async fn close(&self) {
        let mut changes = self.changed.subscribe();
        self.state().closed = true;
        loop {
            if self.state().running == 0 {
                return;
            }
            if changes.changed().await.is_err() {
                return;
            }
        }
    }

    pub fn open(&self) {
        self.state().closed = false;
        self.changed.send_replace(());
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
