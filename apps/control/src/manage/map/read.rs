//! Asks everybody for the map: the ledger first, then all others side by side.

use super::Outside;
use std::fmt::Display;
use std::future::Future;
use std::time::Duration;
use yours_core::ids::ReleaseId;
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::platform::Room;
use yours_core::serves::World;
use yours_core::time::Time;
use yours_core::version::{UpdateRecord, VersionRecord};
use yours_updates::run::Stands;

/// So long we wait for everybody but the ledger, all together. (starting value)
const WAIT: Duration = Duration::from_secs(2);

/// `None` is what somebody did not tell us. The reason is in the log.
pub(super) struct Facts {
    /// Oldest first.
    pub versions: Vec<VersionRecord>,
    /// Without those that are gone.
    pub machines: Vec<MachineRecord>,
    /// The one that is not cleared up yet.
    pub update: Option<UpdateRecord>,
    pub results: Option<Vec<Stands>>,
    pub live: Option<ReleaseId>,
    pub room: Option<Room>,
    /// When we looked.
    pub now: Time,
}

pub(super) async fn all(outside: &Outside) -> Result<Facts, LedgerError> {
    let now = outside.clock.now();
    let updates = outside.ledger.updates().await?;
    let update = updates.into_iter().find(|one| !one.cleared_up);
    let versions = outside.ledger.versions().await?;
    let mut machines = outside.ledger.machines().await?;
    machines.retain(|one| one.state != MachineState::Gone);

    let results = async {
        match (&update, &outside.results) {
            (Some(update), Some(results)) => {
                in_time("the results of the update", results.results(update)).await
            }
            _ => None,
        }
    };
    let live = in_time("the live release", outside.release.live(&World::Live));
    let room = in_time("the memory of the server", outside.capacity.room());
    let (results, live, room) = tokio::join!(results, live, room);
    Ok(Facts {
        versions,
        machines,
        update,
        results,
        live: live.map(|live| live.release),
        room,
        now,
    })
}

async fn in_time<T, E: Display>(
    what: &str,
    answer: impl Future<Output = Result<T, E>>,
) -> Option<T> {
    match tokio::time::timeout(WAIT, answer).await {
        Ok(Ok(it)) => Some(it),
        Ok(Err(error)) => {
            tracing::warn!(%error, "{what}: the map can't read it");
            None
        }
        Err(_) => {
            tracing::warn!("{what}: no answer in time for the map");
            None
        }
    }
}
