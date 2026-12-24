use super::{
    Outside, Settings,
    activity::Leases,
    locks::{Held, Locks, Names},
    room::Book,
    unfinished::Unfinished,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::oneshot;
use yours_core::ids::{PointId, VersionId};
use yours_core::lease::Lease;
use yours_core::machine::MachineRecord;
use yours_core::operation::Runner;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::LedgerError;
use yours_core::serves::{Serves, World};

pub(super) type Key = (World, Serves);
type Waiting = Vec<oneshot::Sender<Result<Lease, FleetError>>>;

/// The entry in `flights` for a task that works on it. When the task ends in any way, a panic too,
/// the entry is gone: whoever waited hears of it at once, and the next request begins again.
struct Flight<'a> {
    flights: &'a Mutex<BTreeMap<Key, Waiting>>,
    /// `None` once it has landed. A new flight for the same key may have begun since then.
    key: Option<&'a Key>,
}

impl Flight<'_> {
    fn land(&mut self) -> Waiting {
        let key = self.key.take();
        key.and_then(|key| lock(self.flights).remove(key))
            .unwrap_or_default()
    }
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        self.land();
    }
}

pub(super) struct Coordinator {
    pub outside: Outside,
    pub settings: Settings,
    pub runner: Runner,
    pub locks: Locks,
    pub unfinished: Unfinished,
    pub room: Arc<Book>,
    pub leases: Arc<Leases>,
    /// `publish` has no row of its own until the wish builder stores the version.
    pub published: Mutex<BTreeMap<VersionId, PointId>>,
    /// Requests that wait for the same machine. One task works for all of them.
    flights: Mutex<BTreeMap<Key, Waiting>>,
}

/// Only for a few lines without an `await`.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) async fn wait<T>(
    task: tokio::task::JoinHandle<Result<T, FleetError>>,
) -> Result<T, FleetError> {
    task.await.map_err(|error| LedgerError::Failed {
        why: format!("fleet task ended: {error}"),
    })?
}

impl Coordinator {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self {
            runner: Runner::new(outside.ledger.clone(), outside.hook.clone()),
            outside,
            settings,
            locks: Locks::default(),
            unfinished: Unfinished::default(),
            room: Arc::default(),
            leases: Arc::default(),
            published: Mutex::default(),
            flights: Mutex::default(),
        }
    }

    pub async fn lease(self: &Arc<Self>, key: Key) -> Result<Lease, FleetError> {
        let (send, receive) = oneshot::channel();
        let begins = {
            let mut flights = lock(&self.flights);
            let waiting = flights.entry(key.clone()).or_default();
            let begins = waiting.is_empty();
            waiting.push(send);
            begins
        };
        if begins {
            let this = self.clone();
            tokio::spawn(async move { this.answer(key).await });
        }
        tokio::time::timeout(self.settings.answer_within, receive)
            .await
            .map_err(|_| FleetError::StillStarting)?
            .map_err(|_| LedgerError::Failed {
                why: "fleet request task ended".to_owned(),
            })?
    }

    async fn answer(self: Arc<Self>, key: Key) {
        let mut flight = Flight {
            flights: &self.flights,
            key: Some(&key),
        };
        let ready = self.ready(&key).await;
        let waiting = flight.land();
        // The names are still held, so nobody puts the machine to sleep before the leases count.
        for send in waiting {
            if !send.is_closed() {
                let answer = match &ready {
                    Ok((_held, row)) => Ok(self.hold(row)),
                    Err(error) => Err(error.clone()),
                };
                // Whoever left in the meantime gives the lease back at once.
                let _ = send.send(answer);
            }
        }
    }

    async fn ready(&self, key: &Key) -> Result<(Held, MachineRecord), FleetError> {
        self.load().await?;
        let names = Names::of_app(&key.0, &key.1);
        let held = self.locks.take(names.clone()).await;
        if !self.unfinished.removes(&names)
            && let Some(row) = self.known_to_run(key).await?
        {
            return Ok((held, row));
        }
        drop(held);
        let (held, _late) = self.enter(names).await?;
        let row = self.find_or_start(&held, key).await?;
        self.leases.remember(key, &row.id);
        Ok((held, row))
    }
}
