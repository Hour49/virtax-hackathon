use super::operations::{Source, Work, decode, earlier, encode, ledger};
use super::room::Sent;
use serde::{Deserialize, Serialize};
use yours_core::ids::{DiskId, MachineId, NetworkId, PointId};
use yours_core::machine::MachineState;
use yours_core::operation::{Found, Made, SoFar, StepError};
use yours_core::ports::platform::{PlatformError, Tag, Which};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Created {
    pub machine: MachineId,
    pub disk: DiskId,
}

fn settle<T>(sent: Option<Sent>, answer: &Result<T, PlatformError>) {
    if let Some(sent) = sent {
        sent.settle(answer);
    }
}

impl Work {
    pub async fn machine(
        &self,
        so_far: &SoFar,
        source: &Source,
        (network, disk): (&str, Option<&str>),
        memory_bytes: u64,
    ) -> Result<Made, StepError> {
        let network: NetworkId = earlier(so_far, network)?;
        let tag = &so_far.tag;
        let sent = || self.room.as_ref().map(|room| room.send(memory_bytes));
        let (machine, disk) = match source {
            Source::Image(image) => {
                let (machines, size) = (&self.outside.machines, self.settings.app);
                let sent = sent();
                let machine = machines.create(image, size, &network, tag).await;
                settle(sent, &machine);
                let machine = machine?;
                let disk = self.image_disk(tag).await?;
                (machine, disk)
            }
            Source::Point(point) => {
                let disk = disk.ok_or_else(|| StepError::Failed {
                    why: "fork has no disk step".to_owned(),
                })?;
                let disk: DiskId = earlier(so_far, disk)?;
                let machines = &self.outside.machines;
                let sent = sent();
                let machine = machines.start_from(point, &disk, &network, tag).await;
                settle(sent, &machine);
                (machine?, disk)
            }
        };
        encode(&Created { machine, disk })
    }

    async fn image_disk(&self, tag: &Tag) -> Result<DiskId, StepError> {
        let disks = self.outside.disks.list(&Which::MadeBy(tag.clone())).await?;
        if let [disk] = disks.as_slice() {
            return Ok(disk.id.clone());
        }
        Err(StepError::Unknown {
            why: "image machine has no unique labelled boot disk".to_owned(),
        })
    }

    pub async fn find_machine(
        &self,
        so_far: &SoFar,
        disk: &Option<String>,
    ) -> Result<Found, StepError> {
        let machines = self
            .outside
            .machines
            .list(&Which::MadeBy(so_far.tag.clone()))
            .await?;
        let [machine] = machines.as_slice() else {
            return Ok(Found::Unsure);
        };
        let disk = match disk {
            Some(step) => earlier(so_far, step)?,
            None => self.image_disk(&so_far.tag).await?,
        };
        Ok(Found::Done(encode(&Created {
            machine: machine.id.clone(),
            disk,
        })?))
    }

    pub async fn capture(&self, so_far: &SoFar, name: &str) -> Result<Made, StepError> {
        let made: Created = earlier(so_far, name)?;
        for attempt in 0..3 {
            let point = self
                .outside
                .points
                .capture(&made.machine, &so_far.tag)
                .await?;
            match self.outside.points.ready(&point).await {
                Ok(()) => return encode(&point),
                Err(error @ PlatformError::Unknown { .. }) => return Err(error.into()),
                Err(error) => {
                    self.outside.points.remove(&point).await?;
                    if attempt == 2 {
                        return Err(error.into());
                    }
                }
            }
        }
        Err(StepError::Failed {
            why: "point attempts exhausted".to_owned(),
        })
    }

    pub async fn find_point(&self, so_far: &SoFar) -> Result<Found, StepError> {
        let points = self
            .outside
            .points
            .list(&Which::MadeBy(so_far.tag.clone()))
            .await?;
        let [point] = points.as_slice() else {
            return Ok(Found::Unsure);
        };
        self.outside.points.ready(&point.id).await?;
        Ok(Found::Done(encode(&point.id)?))
    }

    pub async fn remove_machine(&self, machine: &MachineId) -> Result<(), StepError> {
        if let Some(mut row) = self.outside.ledger.machine(machine).await.map_err(ledger)? {
            if !matches!(row.state, MachineState::Retiring | MachineState::Gone) {
                row.state = MachineState::Retiring;
                self.outside
                    .ledger
                    .save_machine(&row)
                    .await
                    .map_err(ledger)?;
            }
            self.outside.machines.remove(machine).await?;
            if row.state != MachineState::Gone {
                row.state = MachineState::Gone;
                self.outside
                    .ledger
                    .save_machine(&row)
                    .await
                    .map_err(ledger)?;
            }
        } else {
            self.outside.machines.remove(machine).await?;
        }
        Ok(())
    }

    pub async fn undo_machine(&self, so_far: &SoFar, made: Option<&Made>) -> Result<(), StepError> {
        // The saved result is useful even if listing is eventually consistent.
        if let Some(made) = made {
            self.remove_machine(&decode::<Created>(made.clone())?.machine)
                .await?;
        }
        let which = Which::MadeBy(so_far.tag.clone());
        for machine in self.outside.machines.list(&which).await? {
            self.remove_machine(&machine.id).await?;
        }
        for disk in self.outside.disks.list(&which).await? {
            self.outside.disks.remove(&disk.id).await?;
        }
        Ok(())
    }

    pub async fn undo_point(&self, so_far: &SoFar, made: Option<&Made>) -> Result<(), StepError> {
        if let Some(made) = made {
            self.outside
                .points
                .remove(&decode::<PointId>(made.clone())?)
                .await?;
        }
        for point in self
            .outside
            .points
            .list(&Which::MadeBy(so_far.tag.clone()))
            .await?
        {
            self.outside.points.remove(&point.id).await?;
        }
        Ok(())
    }
}
