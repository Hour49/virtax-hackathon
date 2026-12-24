use super::{
    coordinator::Coordinator,
    decisions,
    operations::{Action, Retirement, Work, ledger},
};
use std::collections::BTreeSet;
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId, VersionId};
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::StepError;
use yours_core::ports::fleet::{FleetError, Retire};
use yours_core::ports::platform::Which;

impl Work {
    pub async fn clean(&self, operation: &OperationId) -> Result<(), StepError> {
        // Each list is restricted by the port to our mark, and then by this operation.
        self.clean_machines(operation).await?;
        for disk in self.outside.disks.list(&Which::AllOurs).await? {
            if disk.tag.is_some_and(|tag| &tag.operation == operation) {
                self.outside.disks.remove(&disk.id).await?;
            }
        }
        for network in self.outside.networks.list(&Which::AllOurs).await? {
            if network.tag.is_some_and(|tag| &tag.operation == operation) {
                self.outside.networks.remove(&network.id).await?;
            }
        }
        Ok(())
    }

    pub async fn clean_machines(&self, operation: &OperationId) -> Result<(), StepError> {
        for machine in self.outside.machines.list(&Which::AllOurs).await? {
            if machine.tag.is_some_and(|tag| &tag.operation == operation) {
                self.remove_machine(&machine.id).await?;
            }
        }
        Ok(())
    }

    async fn delete_resources(&self, rows: &[MachineRecord]) -> Result<(), StepError> {
        // All machines precede disks and networks, including a test world's shared network.
        for row in rows {
            self.outside.machines.remove(&row.id).await?;
        }
        for row in rows {
            self.outside.disks.remove(&row.disk).await?;
        }
        let remaining = self.outside.ledger.machines().await.map_err(ledger)?;
        let networks: BTreeSet<_> = rows.iter().map(|row| row.network.clone()).collect();
        for network in networks {
            let in_use = remaining.iter().any(|other| {
                other.network == network
                    && other.state != MachineState::Gone
                    && !rows.iter().any(|row| row.id == other.id)
            });
            if !in_use {
                self.outside.networks.remove(&network).await?;
            }
        }
        Ok(())
    }

    pub async fn delete(
        &self,
        machines: &[MachineId],
        point: &Option<PointId>,
        release: &Option<ReleaseId>,
        version: &Option<VersionId>,
        retirement: Retirement,
    ) -> Result<(), StepError> {
        let mut rows = Vec::new();
        for machine in machines {
            if let Some(row) = self.outside.ledger.machine(machine).await.map_err(ledger)? {
                rows.push(row);
            }
        }
        // The operation is durable before waiting, while the data service still sees Running.
        if retirement == Retirement::Wait {
            self.leases.drain(&rows, self.settings.lease_limit).await;
        }
        for row in &mut rows {
            if !matches!(row.state, MachineState::Retiring | MachineState::Gone) {
                row.state = MachineState::Retiring;
                self.outside
                    .ledger
                    .save_machine(row)
                    .await
                    .map_err(ledger)?;
            }
        }
        self.delete_resources(&rows).await?;
        for mut row in rows {
            if row.state != MachineState::Gone {
                row.state = MachineState::Gone;
                self.outside
                    .ledger
                    .save_machine(&row)
                    .await
                    .map_err(ledger)?;
            }
            self.leases.forget(&row.id);
        }
        if let Some(point) = point {
            self.outside.points.remove(point).await?;
        }
        if let Some(release) = release {
            self.outside
                .ledger
                .remove_base(release)
                .await
                .map_err(ledger)?;
        }
        if let Some(version) = version
            && let Some(mut row) = self.outside.ledger.version(version).await.map_err(ledger)?
        {
            row.build = None;
            self.outside
                .ledger
                .save_version(&row)
                .await
                .map_err(ledger)?;
        }
        Ok(())
    }
}

impl Coordinator {
    pub async fn remove_rows(&self, rows: Vec<MachineRecord>) -> Result<(), FleetError> {
        self.remove_rows_with(rows, Retirement::Wait).await
    }

    pub async fn remove_rows_with(
        &self,
        rows: Vec<MachineRecord>,
        retirement: Retirement,
    ) -> Result<(), FleetError> {
        let action = Action::Delete {
            machines: rows.into_iter().map(|row| row.id).collect(),
            point: None,
            release: None,
            version: None,
            retirement,
        };
        self.perform("fleet/remove", vec![("delete".to_owned(), action)])
            .await?;
        Ok(())
    }

    pub async fn retire(&self, what: Retire) -> Result<(), FleetError> {
        let mut catalog = self.gate.lock().await;
        let _pending_cleanup = self.recover().await?;
        let rows: Vec<_> = self
            .outside
            .ledger
            .machines()
            .await?
            .into_iter()
            .filter(|row| decisions::matches(row, &what) && row.state != MachineState::Gone)
            .collect();
        let (point, release, version) = match what {
            Retire::Version(version) => {
                let cached = catalog.published.get(&version).cloned();
                let recorded = self
                    .outside
                    .ledger
                    .version(&version)
                    .await?
                    .and_then(|row| row.build.map(|build| build.clean_point));
                (recorded.or(cached), None, Some(version))
            }
            Retire::Release(release) => {
                let point = self
                    .outside
                    .ledger
                    .base(&release)
                    .await?
                    .map(|base| base.point);
                (point, Some(release), None)
            }
            Retire::World(_) | Retire::Machines(_) => (None, None, None),
        };
        let action = Action::Delete {
            machines: rows.into_iter().map(|row| row.id).collect(),
            point,
            release,
            version: version.clone(),
            retirement: Retirement::Wait,
        };
        self.perform("fleet/retire", vec![("delete".to_owned(), action)])
            .await?;
        if let Some(version) = version {
            catalog.published.remove(&version);
        }
        Ok(())
    }
}
