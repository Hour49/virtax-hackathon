use super::{
    coordinator::{Catalog, Coordinator},
    decisions::{self, Idle},
    operations::{Retirement, step_error},
    steps::health,
};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::platform::{Phase, PlatformError};
use yours_core::serves::{Serves, World};

impl Coordinator {
    pub async fn change(
        &self,
        row: &mut MachineRecord,
        state: MachineState,
    ) -> Result<(), FleetError> {
        if row.state == state {
            return Ok(());
        }
        if !row.state.may_become(state) {
            return Err(PlatformError::Refused {
                why: format!("invalid fleet transition {:?} -> {state:?}", row.state),
            }
            .into());
        }
        let mut next = row.clone();
        next.state = state;
        self.outside.ledger.save_machine(&next).await?;
        *row = next;
        Ok(())
    }

    async fn observe(&self, row: &mut MachineRecord) -> Result<Phase, FleetError> {
        let phase = self.outside.machines.phase(&row.id).await?;
        let target = match phase {
            Phase::Running => MachineState::Running,
            Phase::Asleep => MachineState::Sleeping,
            Phase::Stopped | Phase::Failed => return Ok(phase),
            Phase::Moving => return Err(FleetError::StillStarting),
        };
        if row.state != target {
            self.change(row, MachineState::Unknown).await?;
            if target == MachineState::Running {
                health(&self.outside, self.settings, &row.id)
                    .await
                    .map_err(step_error)?;
            }
            self.change(row, target).await?;
        }
        Ok(phase)
    }

    pub async fn find_or_start(
        &self,
        catalog: &mut Catalog,
        world: &World,
        serves: &Serves,
    ) -> Result<MachineRecord, FleetError> {
        let _pending_cleanup = self.recover().await?;
        let point = match world {
            World::Live => Some(self.point_for(catalog, serves).await?),
            World::Test(_) => None,
        };
        let rows = self.outside.ledger.machines().await?;
        let found = rows.into_iter().find(|row| {
            row.world == *world
                && row.purpose == Purpose::App(serves.clone())
                && row.state != MachineState::Gone
        });
        if let Some(row) = found
            && let Some(ready) = self.reuse(row, world).await?
        {
            return Ok(ready);
        }
        self.start(
            point.ok_or(FleetError::NotBuilt)?,
            world.clone(),
            Purpose::App(serves.clone()),
        )
        .await
    }

    async fn reuse(
        &self,
        mut row: MachineRecord,
        world: &World,
    ) -> Result<Option<MachineRecord>, FleetError> {
        let mut retirement = Retirement::Wait;
        if row.state != MachineState::Retiring {
            match self.observe(&mut row).await {
                Ok(Phase::Running | Phase::Asleep) => {
                    if row.state == MachineState::Sleeping {
                        self.wake(&mut row).await?;
                    }
                    return Ok(Some(row));
                }
                Ok(Phase::Failed) => retirement = Retirement::Failed,
                Ok(Phase::Stopped) | Err(FleetError::Platform(PlatformError::Gone)) => {}
                Ok(Phase::Moving) => return Err(FleetError::StillStarting),
                Err(error) => return Err(error),
            }
        }
        if matches!(world, World::Test(_)) {
            return Err(FleetError::CannotStart {
                why: "test machine failed; make a new world".to_owned(),
            });
        }
        self.remove_rows_with(vec![row], retirement).await?;
        Ok(None)
    }

    async fn sleep(&self, row: &mut MachineRecord) -> Result<(), FleetError> {
        self.change(row, MachineState::Draining).await?;
        if let Err(error) = self.outside.machines.sleep(&row.id).await {
            self.change(row, MachineState::Unknown).await?;
            return Err(error.into());
        }
        self.change(row, MachineState::Sleeping).await
    }

    async fn wake(&self, row: &mut MachineRecord) -> Result<(), FleetError> {
        self.make_room(self.settings.app.memory_bytes).await?;
        self.change(row, MachineState::Waking).await?;
        if let Err(error) = self.outside.machines.wake(&row.id).await {
            self.change(row, MachineState::Unknown).await?;
            return Err(error.into());
        }
        if let Err(error) = health(&self.outside, self.settings, &row.id).await {
            self.remove_rows(vec![row.clone()]).await?;
            return Err(step_error(error));
        }
        self.change(row, MachineState::Running).await
    }

    pub async fn make_room(&self, bytes: u64) -> Result<(), FleetError> {
        if self.outside.capacity.room().await?.fits(bytes) {
            return Ok(());
        }
        let mut idle = self.outside.ledger.machines().await?;
        for row in &mut idle {
            self.last_used(row);
        }
        idle.retain(|row| {
            decisions::private(row)
                && self.open(&row.id) == 0
                && !matches!(
                    row.state,
                    MachineState::Gone | MachineState::Retiring | MachineState::Sleeping
                )
        });
        idle.sort_by_key(|row| (row.last_used, row.id.clone()));
        for mut row in idle {
            if self.observe(&mut row).await? == Phase::Running {
                self.sleep(&mut row).await?;
            }
            if self.outside.capacity.room().await?.fits(bytes) {
                return Ok(());
            }
        }
        Err(FleetError::Full)
    }

    pub async fn tidy(&self) -> Result<(), FleetError> {
        let _guard = self.gate.lock().await;
        let mut first = match self.recover().await {
            Ok(pending) => pending,
            Err(error) => Some(error),
        };
        for mut row in self.outside.ledger.machines().await? {
            if let Err(error) = self.tidy_one(&mut row).await {
                first.get_or_insert(error);
            }
        }
        first.map_or(Ok(()), Err)
    }

    async fn tidy_one(&self, row: &mut MachineRecord) -> Result<(), FleetError> {
        if row.state == MachineState::Gone {
            return Ok(());
        }
        if row.state == MachineState::Retiring {
            return self.remove_rows(vec![row.clone()]).await;
        }
        if self.open(&row.id) != 0 {
            return Ok(());
        }
        if !matches!(row.state, MachineState::Running | MachineState::Sleeping) {
            match self.observe(row).await {
                Ok(Phase::Running | Phase::Asleep) => {}
                Ok(Phase::Failed | Phase::Stopped)
                | Err(FleetError::Platform(PlatformError::Gone)) => {
                    return self.remove_rows(vec![row.clone()]).await;
                }
                Ok(Phase::Moving) => return Err(FleetError::StillStarting),
                Err(error) => return Err(error),
            }
        }
        let previous = row.last_used;
        self.last_used(row);
        if previous != row.last_used {
            self.outside.ledger.save_machine(row).await?;
        }
        if matches!(row.purpose, Purpose::Workspace { .. }) {
            return self.remove_rows(vec![row.clone()]).await;
        }
        match decisions::idle(
            row,
            self.open(&row.id),
            self.outside.clock.now(),
            self.settings,
        ) {
            Idle::Keep => Ok(()),
            Idle::Sleep => self.sleep(row).await,
            Idle::Remove => self.remove_rows(vec![row.clone()]).await,
        }
    }
}
