use super::{
    compare::is_of_live,
    coordinator::{Coordinator, Key},
    decisions::{self, Idle},
    locks::{Held, Names},
    operations::{Retirement, step_error},
    room::Reservation,
    steps::health,
};
use crate::policy::{Fork, sleep_first};
use std::collections::BTreeMap;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::StepError;
use yours_core::ports::fleet::{FleetError, FreeRoom};
use yours_core::ports::platform::{Phase, PlatformError};
use yours_core::serves::World;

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

    /// For a machine that runs and has no healthy app: the next request gets a new one. Only that of
    /// a test world stays, because whoever made the world removes it as a whole.
    async fn cannot_start(
        &self,
        held: &Held,
        row: &MachineRecord,
        health: StepError,
    ) -> FleetError {
        if row.world == World::Live
            && let Err(error) = self.remove_with(held, row, Retirement::Wait).await
        {
            return error;
        }
        step_error(health)
    }

    async fn observe(&self, held: &Held, row: &mut MachineRecord) -> Result<Phase, FleetError> {
        let phase = self.outside.machines.phase(&row.id).await?;
        let target = match phase {
            Phase::Running => MachineState::Running,
            Phase::Asleep => MachineState::Sleeping,
            Phase::Stopped | Phase::Failed => return Ok(phase),
            Phase::Moving => return Err(FleetError::StillStarting),
        };
        if row.state != target {
            if target == MachineState::Sleeping {
                self.found_asleep(row).await?;
                return Ok(phase);
            }
            self.change(row, MachineState::Unknown).await?;
            if let Err(error) = health(&self.outside, self.settings, &row.id).await {
                return Err(self.cannot_start(held, row, error).await);
            }
            self.change(row, target).await?;
        }
        Ok(phase)
    }

    /// Virtax says that it sleeps, and its row says something else. Only `Draining` has counted this sleep for
    /// sure. In any other state it may be a new one, for example because the VM was stopped, so it counts.
    async fn found_asleep(&self, row: &mut MachineRecord) -> Result<(), FleetError> {
        let mut found = row.clone();
        if row.state != MachineState::Draining {
            found.sleeps = found.sleeps.saturating_add(1);
        }
        self.change(&mut found, MachineState::Unknown).await?;
        self.change(&mut found, MachineState::Sleeping).await?;
        *row = found;
        Ok(())
    }

    /// The machine that this request used before, if it still runs. Costs one look into the ledger
    /// and one question to the platform.
    pub async fn known_to_run(&self, key: &Key) -> Result<Option<MachineRecord>, FleetError> {
        let Some(id) = self.leases.known(key) else {
            return Ok(None);
        };
        let row = self.outside.ledger.machine(&id).await?;
        let Some(row) = row.filter(|row| row.state == MachineState::Running) else {
            return Ok(None);
        };
        match self.outside.machines.phase(&id).await {
            Ok(Phase::Running) => Ok(Some(row)),
            Ok(Phase::Moving | Phase::Asleep | Phase::Stopped | Phase::Failed)
            | Err(PlatformError::Gone) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn find_or_start(
        &self,
        held: &Held,
        (world, serves): &Key,
    ) -> Result<MachineRecord, FleetError> {
        let purpose = Purpose::App(serves.clone());
        let rows = self.outside.ledger.machines().await?;
        let found = rows.into_iter().find(|row| {
            row.world == *world && row.purpose == purpose && row.state != MachineState::Gone
        });
        if let Some(row) = found
            && let Some(ready) = self.reuse(held, row).await?
        {
            return Ok(ready);
        }
        match world {
            World::Live => {
                self.may_start(serves).await?;
                let point = self.point_for(serves).await?;
                self.start(held, point, World::Live, purpose).await
            }
            World::Test(_) => Err(FleetError::NotBuilt),
        }
    }

    async fn reuse(
        &self,
        held: &Held,
        mut row: MachineRecord,
    ) -> Result<Option<MachineRecord>, FleetError> {
        let mut retirement = Retirement::Wait;
        if row.state != MachineState::Retiring {
            match self.observe(held, &mut row).await {
                Ok(Phase::Running | Phase::Asleep) => {
                    if row.state == MachineState::Sleeping {
                        self.wake(held, &mut row).await?;
                    }
                    return Ok(Some(row));
                }
                Ok(Phase::Failed) => retirement = Retirement::Failed,
                Ok(Phase::Stopped) | Err(FleetError::Platform(PlatformError::Gone)) => {}
                Ok(Phase::Moving) => return Err(FleetError::StillStarting),
                Err(error) => return Err(error),
            }
        }
        if matches!(row.world, World::Test(_)) {
            return Err(FleetError::CannotStart {
                why: "test machine failed; make a new world".to_owned(),
            });
        }
        // Its disk or its network may still be there. That is no reason to wait.
        let _late = self.remove_with(held, &row, retirement).await?;
        Ok(None)
    }

    /// For a machine that runs, whatever its row says.
    async fn sleep(&self, row: &mut MachineRecord) -> Result<(), FleetError> {
        if row.state != MachineState::Running {
            self.change(row, MachineState::Unknown).await?;
            self.change(row, MachineState::Running).await?;
        }
        let bytes = self.settings.app.memory_bytes;
        let leaving = self.room.leave(&*self.outside.capacity, bytes).await?;
        // Counted before virtax is asked. So each try that ends in a crash, in an error or without an answer can
        // make it one too many, and none makes it one too few.
        let mut counted = row.clone();
        counted.sleeps = counted.sleeps.saturating_add(1);
        self.change(&mut counted, MachineState::Draining).await?;
        *row = counted;
        let asleep = self.outside.machines.sleep(&row.id).await;
        leaving.settle(&asleep);
        if let Err(error) = asleep {
            self.change(row, MachineState::Unknown).await?;
            return Err(error.into());
        }
        self.change(row, MachineState::Sleeping).await
    }

    async fn wake(&self, held: &Held, row: &mut MachineRecord) -> Result<(), FleetError> {
        let bytes = self.settings.app.memory_bytes;
        let room = self.make_room(bytes).await?;
        self.change(row, MachineState::Waking).await?;
        let sent = room.send(bytes);
        let awake = self.outside.machines.wake(&row.id).await;
        sent.settle(&awake);
        if let Err(error) = awake {
            self.change(row, MachineState::Unknown).await?;
            return Err(error.into());
        }
        if let Err(error) = health(&self.outside, self.settings, &row.id).await {
            return Err(self.cannot_start(held, row, error).await);
        }
        self.change(row, MachineState::Running).await
    }

    /// Reserves room, and puts idle forks to sleep for it, the one that was idle longest first. One that is
    /// not worth another sleep is removed instead. A fork that somebody works on is passed over, so this
    /// never waits for another machine's names. If not even all of them make enough room, they stay awake.
    pub async fn make_room(&self, bytes: u64) -> Result<Reservation, FleetError> {
        let capacity = &*self.outside.capacity;
        let no_room = match self.room.reserve(capacity, bytes).await? {
            Ok(room) => return Ok(room),
            Err(no_room) => no_room,
        };
        let idle = self.idle_forks().await?;
        let all = self
            .settings
            .app
            .memory_bytes
            .saturating_mul(idle.len() as u64);
        if !no_room.is_enough_without(all, bytes) {
            return Err(FleetError::Full);
        }
        let mut first = None;
        for row in idle {
            match self.put_aside(&row).await {
                Ok(false) => {}
                Ok(true) => {
                    if let Ok(room) = self.room.reserve(capacity, bytes).await? {
                        return Ok(room);
                    }
                }
                // The next one may still sleep.
                Err(error) => first = first.or(Some(error)),
            }
        }
        Err(first.unwrap_or(FleetError::Full))
    }

    /// The forks that `make_room` may put to sleep or remove, as far as their rows say it, in the order of the rule.
    async fn idle_forks(&self) -> Result<Vec<MachineRecord>, FleetError> {
        let mut rows = BTreeMap::new();
        let mut forks = Vec::new();
        for mut row in self.outside.ledger.machines().await? {
            if !decisions::may_sleep(&row) {
                continue;
            }
            self.last_used(&mut row);
            let fork = Fork {
                // Or about to be. Whoever calls this asks virtax.
                is_awake: true,
                open_leases: self.leases.open(&row.id),
                last_used: row.last_used,
                sleeps: row.sleeps,
            };
            forks.push((row.id.clone(), fork));
            rows.insert(row.id.clone(), row);
        }
        let order = sleep_first(forks);
        Ok(order.iter().filter_map(|id| rows.remove(id)).collect())
    }

    pub async fn free_room(&self) -> Result<FreeRoom, FleetError> {
        // First what is free. A fork that falls asleep after that is in neither number, and never in both.
        let bytes = self.room.left(&*self.outside.capacity).await?;
        let app_bytes = self.settings.app.memory_bytes;
        let mut idle_bytes: u64 = 0;
        for row in self.idle_forks().await? {
            match self.outside.machines.phase(&row.id).await {
                Ok(Phase::Running) => idle_bytes = idle_bytes.saturating_add(app_bytes),
                Ok(Phase::Moving | Phase::Asleep | Phase::Stopped | Phase::Failed)
                | Err(PlatformError::Gone) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(FreeRoom {
            bytes,
            idle_bytes,
            app_bytes,
            database_bytes: self.settings.database.memory_bytes,
        })
    }

    /// Puts an idle fork to sleep, or removes it. `false`: it is in use, or it takes no room.
    async fn put_aside(&self, row: &MachineRecord) -> Result<bool, FleetError> {
        let Some((held, mut row)) = self.idle_row(row).await? else {
            return Ok(false);
        };
        if matches!(row.state, MachineState::Retiring | MachineState::Sleeping) {
            return Ok(false);
        }
        match self.outside.machines.phase(&row.id).await {
            Ok(Phase::Running) => {}
            Ok(Phase::Moving | Phase::Asleep | Phase::Stopped | Phase::Failed)
            | Err(PlatformError::Gone) => return Ok(false),
            Err(error) => return Err(error.into()),
        }
        if self.settings.costs.is_worth_a_sleep(row.sleeps) {
            self.sleep(&mut row).await?;
            return Ok(true);
        }
        let bytes = self.settings.app.memory_bytes;
        let leaving = self.room.leave(&*self.outside.capacity, bytes).await?;
        // Its disk or its network may still be there. They take no room.
        let _late = self.remove_with(&held, &row, Retirement::Wait).await?;
        leaving.has_left();
        Ok(true)
    }

    /// The names of this machine and its row of now. `None`: somebody works on it or has a lease, or
    /// it is gone.
    async fn idle_row(
        &self,
        row: &MachineRecord,
    ) -> Result<Option<(Held, MachineRecord)>, FleetError> {
        if row.state == MachineState::Gone {
            return Ok(None);
        }
        let Some(held) = self.locks.try_take(Names::of(row)) else {
            return Ok(None);
        };
        if self.unfinished.removes(held.names()) || self.leases.open(&row.id) != 0 {
            return Ok(None);
        }
        let now = self.outside.ledger.machine(&row.id).await?;
        let mut now = now.filter(|row| row.state != MachineState::Gone);
        if let Some(row) = &mut now {
            self.last_used(row);
        }
        Ok(now.map(|row| (held, row)))
    }

    pub async fn tidy(&self) -> Result<(), FleetError> {
        self.load().await?;
        let mut first = self.end_all().await;
        for row in self.outside.ledger.machines().await? {
            if let Err(error) = self.tidy_one(&row).await {
                first.get_or_insert(error);
            }
        }
        first.map_or(Ok(()), Err)
    }

    /// It never waits for a guest: a machine that runs and was not asked for its health yet stays
    /// `Unknown` until somebody wants it.
    async fn tidy_one(&self, seen: &MachineRecord) -> Result<(), FleetError> {
        // The live database belongs to whoever goes back with it. While that is not over, its row is `Retiring`, and
        // its disk is the only other place that has what people saved.
        if is_of_live(seen) {
            return Ok(());
        }
        let Some((held, mut row)) = self.idle_row(seen).await? else {
            return Ok(());
        };
        if matches!(row.purpose, Purpose::Workspace { .. }) {
            return self.remove(&held, &row).await;
        }
        let is_awake = match row.state {
            MachineState::Running => true,
            MachineState::Sleeping => false,
            MachineState::Gone => return Ok(()),
            MachineState::Retiring => return self.remove(&held, &row).await,
            MachineState::Starting
            | MachineState::Draining
            | MachineState::Waking
            | MachineState::Unknown => match self.outside.machines.phase(&row.id).await {
                Ok(Phase::Running) => true,
                Ok(Phase::Asleep) => {
                    self.found_asleep(&mut row).await?;
                    false
                }
                Ok(Phase::Failed | Phase::Stopped) | Err(PlatformError::Gone) => {
                    return self.remove(&held, &row).await;
                }
                Ok(Phase::Moving) => return Err(FleetError::StillStarting),
                Err(error) => return Err(error.into()),
            },
        };
        // The time of the last lease is only in memory until here.
        if row.last_used != seen.last_used {
            self.outside.ledger.save_machine(&row).await?;
        }
        match decisions::idle(&row, is_awake, self.outside.clock.now(), self.settings) {
            Idle::Keep => Ok(()),
            Idle::Sleep => self.sleep(&mut row).await,
            Idle::Remove => self.remove(&held, &row).await,
        }
    }
}
