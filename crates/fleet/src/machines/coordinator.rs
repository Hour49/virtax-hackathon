use super::{Outside, Settings, activity::Leases};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex as SyncMutex, MutexGuard, PoisonError};
use tokio::sync::{Mutex, oneshot};
use yours_core::ids::{PointId, VersionId};
use yours_core::lease::Lease;
use yours_core::operation::Runner;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::LedgerError;
use yours_core::serves::{Serves, World};

type Key = (World, Serves);
type Waiting = Vec<oneshot::Sender<Result<Lease, FleetError>>>;

#[derive(Default)]
pub(super) struct Catalog {
    // publish has no durable version row until the wish builder stores one.
    pub published: BTreeMap<VersionId, PointId>,
}

pub(super) struct Coordinator {
    pub outside: Outside,
    pub settings: Settings,
    pub runner: Runner,
    pub gate: Mutex<Catalog>,
    pub leases: Arc<Leases>,
    flights: SyncMutex<BTreeMap<Key, Waiting>>,
}

pub(super) fn lock<T>(mutex: &SyncMutex<T>) -> MutexGuard<'_, T> {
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
            gate: Mutex::default(),
            leases: Arc::default(),
            flights: SyncMutex::default(),
        }
    }

    pub async fn lease(
        self: &Arc<Self>,
        world: World,
        serves: Serves,
    ) -> Result<Lease, FleetError> {
        let (send, receive) = oneshot::channel();
        let key = (world, serves);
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
        let mut catalog = self.gate.lock().await;
        let ready = self.find_or_start(&mut catalog, &key.0, &key.1).await;
        let waiting = lock(&self.flights).remove(&key).unwrap_or_default();
        // Acquisition and admission/sleep share this lock. A lease is counted before it can
        // reach a caller; a cancelled receiver immediately gives it back.
        for send in waiting {
            if !send.is_closed() {
                let answer = ready.clone().map(|row| self.hold(&row));
                let _ = send.send(answer);
            }
        }
    }
}
