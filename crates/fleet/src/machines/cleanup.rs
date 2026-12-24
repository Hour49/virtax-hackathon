use super::{
    coordinator::{Coordinator, lock},
    decisions,
    locks::{Held, Name, Names},
    operations::{
        Action, COPY_WORLD, PUBLISH, REMOVAL, Retirement, Work, ledger, step_error, taken_back,
    },
    unfinished::input,
};
use std::collections::BTreeSet;
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId, VersionId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{Outcome, StepError};
use yours_core::ports::fleet::{FleetError, Retire};
use yours_core::ports::ledger::{LedgerError, change_version};
use yours_core::ports::platform::Which;
use yours_core::serves::World;
use yours_core::version::VersionRecord;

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

    pub async fn delete_machines(
        &self,
        machines: &[MachineId],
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
                self.mark(row, MachineState::Retiring).await?;
            }
        }
        // All machines precede disks and networks, including a test world's shared network.
        for row in &rows {
            self.outside.machines.remove(&row.id).await?;
        }
        // From here on, a disk or a network that stays holds up nobody. The operation knows them.
        for row in &mut rows {
            if row.state != MachineState::Gone {
                self.mark(row, MachineState::Gone).await?;
            }
            self.leases.forget(&row.id);
        }
        self.delete_resources(&rows).await
    }

    async fn mark(&self, row: &mut MachineRecord, state: MachineState) -> Result<(), StepError> {
        row.state = state;
        let saved = self.outside.ledger.save_machine(row).await;
        saved.map_err(ledger)
    }

    /// The rows go last, because only they know the points.
    pub async fn delete_build(
        &self,
        points: &[PointId],
        release: &Option<ReleaseId>,
        version: &Option<VersionId>,
    ) -> Result<(), StepError> {
        let store = &self.outside.ledger;
        for point in points {
            self.outside.points.remove(point).await?;
        }
        if let Some(release) = release {
            store.remove_base(release).await.map_err(ledger)?;
        }
        if let Some(version) = version
            && let Some(row) = store.version(version).await.map_err(ledger)?
        {
            // A build with another point is not the one that has gone.
            let gone = |row: &VersionRecord| {
                let build = row.build.as_ref()?;
                points.contains(&build.clean_point).then(|| VersionRecord {
                    build: None,
                    ..row.clone()
                })
            };
            let changed = change_version(&**store, row, gone).await;
            let _ = changed.map_err(ledger)?;
        }
        Ok(())
    }
}

/// What goes away besides machines.
#[derive(Default)]
struct Build {
    points: Vec<PointId>,
    release: Option<ReleaseId>,
    version: Option<VersionId>,
}

impl Coordinator {
    /// Done when nothing of it is left.
    pub async fn remove(&self, held: &Held, row: &MachineRecord) -> Result<(), FleetError> {
        let late = self.remove_with(held, row, Retirement::Wait).await?;
        late.map_or(Ok(()), Err)
    }

    /// Done when the machine is gone. The answer is the error if a disk or a network is left.
    pub async fn remove_with(
        &self,
        held: &Held,
        row: &MachineRecord,
        retirement: Retirement,
    ) -> Result<Option<FleetError>, FleetError> {
        let machines = vec![row.id.clone()];
        self.delete(held, machines, Build::default(), retirement)
            .await
    }

    async fn delete(
        &self,
        held: &Held,
        machines: Vec<MachineId>,
        build: Build,
        retirement: Retirement,
    ) -> Result<Option<FleetError>, FleetError> {
        let action = Action::Delete {
            machines,
            points: build.points,
            release: build.release,
            version: build.version,
            retirement,
        };
        let plan = vec![("delete".to_owned(), action)];
        let (id, outcome) = self.begin(held, REMOVAL, plan, None).await?;
        match outcome {
            Outcome::Done(_) => Ok(None),
            Outcome::StillOpen { why, .. } => self.still_open(&id, why).await,
            Outcome::Undone { why } => Err(why.map_or_else(taken_back, step_error)),
        }
    }

    /// First nobody new can come in, then everybody who works on one of the machines ends, and then
    /// we wait for the leases.
    pub async fn retire(&self, what: Retire) -> Result<(), FleetError> {
        let name = match &what {
            Retire::OldForks(_) => return self.retire_old_forks(&what).await,
            Retire::World(id) => Name::World(id.clone()),
            Retire::Worlds(made_for) => made_for.into(),
            Retire::Version(version) | Retire::Machines(version) => Name::Version(version.clone()),
            Retire::Release(release) => Name::Release(release.clone()),
        };
        let (mut held, late) = self.enter_after_all(Names::alone([name.clone()])).await?;
        let mut rows = self.outside.ledger.machines().await?;
        rows.retain(|row| row.state != MachineState::Gone);
        if let Retire::Worlds(_) = &what {
            let made = self.made_under(&name, &rows).await?;
            rows.retain(|row| made.contains(&row.operation));
        } else {
            rows.retain(|row| decisions::matches(row, &what));
        }
        let machines = rows.iter().map(|row| row.id.clone()).collect();
        let more = rows.iter().flat_map(|row| {
            let world = match &row.world {
                World::Test(id) => Some(Name::World(id.clone())),
                World::Live => None,
            };
            let app = match &row.purpose {
                Purpose::App(serves) => Some(Name::App(row.world.clone(), serves.clone())),
                Purpose::Database | Purpose::Workspace { .. } => None,
            };
            // Only the retirement of whole worlds needs them alone.
            let world = world.filter(|_| matches!(&what, Retire::Worlds(_)));
            [world, app].into_iter().flatten()
        });
        self.locks.add(&mut held, Names::alone(more)).await;
        let build = self.build_of(&what).await?;
        let left = self
            .delete(&held, machines, build, Retirement::Wait)
            .await?;
        if let Retire::Version(version) = &what {
            lock(&self.published).remove(version);
        }
        // Something of it is still being undone or removed, so not everything is gone.
        late.or(left).map_or(Ok(()), Err)
    }

    /// In one operation, so that all the leases together have one time limit.
    async fn retire_old_forks(&self, what: &Retire) -> Result<(), FleetError> {
        let old = async || {
            let mut rows = self.outside.ledger.machines().await?;
            rows.retain(|row| row.state != MachineState::Gone && decisions::matches(row, what));
            Ok::<_, FleetError>(rows)
        };
        let names = Names::of_all(&old().await?);
        let (held, late) = self.enter_after_all(names).await?;
        // The tidying can have removed one before its name was ours. One that came later has no name here.
        let mut rows = old().await?;
        rows.retain(|row| Names::of(row).is_in(held.names()));
        let left = match rows.is_empty() {
            true => None,
            false => {
                let machines = rows.into_iter().map(|row| row.id).collect();
                self.delete(&held, machines, Build::default(), Retirement::Wait)
                    .await?
            }
        };
        late.or(left).map_or(Ok(()), Err)
    }

    /// The operations that made these test machines and had this name.
    async fn made_under(
        &self,
        name: &Name,
        rows: &[MachineRecord],
    ) -> Result<BTreeSet<OperationId>, FleetError> {
        let mut made = BTreeSet::new();
        let test = rows.iter().filter(|row| row.world != World::Live);
        let all: BTreeSet<_> = test.map(|row| &row.operation).collect();
        for id in all {
            let operation = self.outside.ledger.operation(id).await?;
            let operation = operation.ok_or_else(|| LedgerError::Damaged {
                why: format!("a machine names the operation {id}, which is not there"),
            })?;
            if operation.kind == COPY_WORLD && input(&operation)?.names.has(name) {
                made.insert(operation.id);
            }
        }
        Ok(made)
    }

    /// Also of a `publish` whose answer nobody got: the label of a point leads to its operation, and that
    /// names the version.
    async fn points_published_for(
        &self,
        version: &VersionId,
    ) -> Result<BTreeSet<PointId>, FleetError> {
        let name = Name::Version(version.clone());
        let mut points = BTreeSet::new();
        for point in self.outside.points.list(&Which::AllOurs).await? {
            let Some(tag) = point.tag else { continue };
            let operation = self.outside.ledger.operation(&tag.operation).await?;
            if let Some(operation) = operation.filter(|one| one.kind == PUBLISH)
                && input(&operation)?.names.has(&name)
            {
                points.insert(point.id);
            }
        }
        Ok(points)
    }

    async fn build_of(&self, what: &Retire) -> Result<Build, FleetError> {
        let ledger = &self.outside.ledger;
        Ok(match what {
            Retire::Version(version) => {
                let cached = lock(&self.published).get(version).cloned();
                let row = ledger.version(version).await?;
                let recorded = row.and_then(|row| row.build.map(|build| build.clean_point));
                let mut points = self.points_published_for(version).await?;
                points.extend(recorded.into_iter().chain(cached));
                Build {
                    points: points.into_iter().collect(),
                    version: Some(version.clone()),
                    ..Build::default()
                }
            }
            Retire::Release(release) => {
                let base = ledger.base(release).await?;
                Build {
                    points: base.map_or(vec![], |base| vec![base.point, base.school]),
                    release: Some(release.clone()),
                    ..Build::default()
                }
            }
            Retire::World(_) | Retire::Worlds(_) | Retire::Machines(_) | Retire::OldForks(_) => {
                Build::default()
            }
        })
    }
}
