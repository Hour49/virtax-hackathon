//! The real `LiveDatabase`: which machine it is, and the way back to a point.

use super::steps::store;
use super::{MachineParts, remove_made_by};
use yours_core::Answer;
use yours_core::ids::{MachineId, PointId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::StepError;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Phase, PlatformError, Tag};
use yours_core::serves::World;

/// The machine of the live database. The ledger says which one it is: the row of a `Database` in the
/// live world that is `Running`. There is never more than one.
///
/// The way back disconnects the data service before anything else, and connects it again only when the
/// new machine runs and is in the ledger. So no save can go to the old one meanwhile. The old
/// machine, its disk and its network are gone in the end.
pub struct LiveMachine {
    parts: MachineParts,
}

impl LiveMachine {
    pub fn new(parts: MachineParts) -> Self {
        Self { parts }
    }

    /// The rows of the live database that are not gone.
    pub(super) async fn rows_in(ledger: &dyn Ledger) -> Result<Vec<MachineRecord>, LedgerError> {
        let mut rows = ledger.machines().await?;
        rows.retain(|row| {
            row.world == World::Live
                && row.purpose == Purpose::Database
                && row.state != MachineState::Gone
        });
        Ok(rows)
    }

    async fn save(&self, row: &mut MachineRecord, state: MachineState) -> Result<(), StepError> {
        row.state = state;
        self.parts.ledger.save_machine(row).await.map_err(ledger)
    }

    /// It can be called again after an end at any place. The ledger says how far it came: as long as
    /// this operation has no running machine there, everything that carries the tag was left half
    /// made.
    async fn replace(&self, point: &PointId, tag: &Tag) -> Result<(), StepError> {
        let parts = &self.parts;
        let disconnected = parts.connections.disconnect(&World::Live).await;
        disconnected.map_err(store)?;
        let rows = Self::rows_in(&*parts.ledger).await.map_err(ledger)?;
        let (new, mut old): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .partition(|row| row.operation == tag.operation && row.state == MachineState::Running);
        let mut new = new.into_iter().next();
        if let Some(row) = &new
            && self.has_ended(&row.id).await?
        {
            // Nobody has used it yet: the doors are closed until this is over. So another one starts from the point.
            old.extend(new.take());
        }
        let new = match new {
            Some(new) => new.id,
            None => {
                // The old machine goes only when there is something to go back to.
                parts.points.ready(point).await?;
                for row in &mut old {
                    if row.state != MachineState::Retiring {
                        self.save(row, MachineState::Retiring).await?;
                    }
                    // Its room is needed, and nothing can reach it any more. Its disk stays until
                    // the new one runs.
                    parts.machines.remove(&row.id).await?;
                }
                let (machines, disks) = (&*parts.machines, &*parts.disks);
                remove_made_by(tag, machines, disks, &*parts.networks).await?;
                self.start(point, tag).await?
            }
        };
        let connected = parts.connections.connect(&World::Live, &new).await;
        connected.map_err(store)?;
        for row in &mut old {
            parts.machines.remove(&row.id).await?;
            parts.disks.remove(&row.disk).await?;
            parts.networks.remove(&row.network).await?;
            self.save(row, MachineState::Gone).await?;
        }
        Ok(())
    }

    /// Only the platform's own report counts. A machine that gives no answer may still run.
    async fn has_ended(&self, machine: &MachineId) -> Result<bool, StepError> {
        match self.parts.machines.phase(machine).await {
            Ok(Phase::Failed | Phase::Stopped) | Err(PlatformError::Gone) => Ok(true),
            Ok(Phase::Running | Phase::Moving | Phase::Asleep) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    /// It counts as the live one from the moment that it is in the ledger.
    async fn start(&self, point: &PointId, tag: &Tag) -> Result<MachineId, StepError> {
        let parts = &self.parts;
        let network = parts.networks.create(tag).await?;
        let disk = parts.points.copy_boot_disk(point, tag).await?;
        let started = parts.machines.start_from(point, &disk, &network, tag);
        let id = started.await?;
        parts.machines.arrived(&id).await?;
        let mut row = MachineRecord {
            id: id.clone(),
            world: World::Live,
            purpose: Purpose::Database,
            state: MachineState::Running,
            operation: tag.operation.clone(),
            disk,
            network,
            last_used: parts.clock.now(),
            sleeps: 0,
        };
        self.save(&mut row, MachineState::Running).await?;
        Ok(id)
    }
}

impl LiveDatabase for LiveMachine {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        Box::pin(async move {
            let rows = Self::rows_in(&*self.parts.ledger).await;
            let rows = rows.map_err(|error| PlatformError::Unknown {
                why: format!("the ledger: {error}"),
            })?;
            let running = rows
                .into_iter()
                .filter(|row| row.state == MachineState::Running);
            let running: Vec<_> = running.map(|row| row.id).collect();
            if let [one] = running.as_slice() {
                return Ok(one.clone());
            }
            Err(PlatformError::Refused {
                why: format!("the ledger names {} live databases", running.len()),
            })
        })
    }

    fn stand_still(&self) -> Answer<'_, (), PlatformError> {
        Box::pin(async move {
            let machine = self.machine().await?;
            self.parts.machines.pause(&machine).await
        })
    }

    fn go_on(&self) -> Answer<'_, (), PlatformError> {
        Box::pin(async move {
            let machine = self.machine().await?;
            self.parts.machines.resume(&machine).await
        })
    }

    fn go_back<'a>(&'a self, point: &'a PointId, tag: &'a Tag) -> Answer<'a, (), StepError> {
        Box::pin(self.replace(point, tag))
    }
}

/// A row may be stored although the answer is an error, so nobody knows.
fn ledger(error: LedgerError) -> StepError {
    StepError::Unknown {
        why: format!("the ledger: {error}"),
    }
}
