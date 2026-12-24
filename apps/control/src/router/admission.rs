//! Global and per-session admission are one atomic decision. Idle session counters are removed.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use yours_core::secret::Secret;

const MAX_REQUESTS: usize = 256;

#[derive(Default)]
struct Counts {
    total: usize,
    sessions: BTreeMap<String, usize>,
}

#[derive(Default)]
pub(super) struct Requests(Mutex<Counts>);

#[derive(Debug, thiserror::Error)]
#[error("the session or router has reached its request limit")]
pub(super) struct Full;

pub(super) struct Place<'a> {
    requests: &'a Requests,
    session: Secret<String>,
}

impl Requests {
    fn counts(&self) -> MutexGuard<'_, Counts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn enter(&self, session: &Secret<String>, limit: usize) -> Result<Place<'_>, Full> {
        let mut counts = self.counts();
        let used = counts
            .sessions
            .get(session.expose())
            .copied()
            .unwrap_or_default();
        if counts.total >= MAX_REQUESTS || used >= limit {
            return Err(Full);
        }
        counts.total += 1;
        counts.sessions.insert(session.expose().clone(), used + 1);
        Ok(Place {
            requests: self,
            session: session.clone(),
        })
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut counts = self.requests.counts();
        counts.total -= 1;
        if let Some(used) = counts.sessions.get_mut(self.session.expose()) {
            *used -= 1;
            if *used == 0 {
                counts.sessions.remove(self.session.expose());
            }
        }
    }
}
