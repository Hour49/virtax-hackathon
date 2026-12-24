//! Which machine's database each world has, on the fake platform and with the rows of `FakeLive`.

use crate::fault::Faults;
use crate::live::{DatabasePoint, FakeLive};
use crate::lock;
use crate::platform::FakePlatform;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::connections::Connections;
use yours_core::ports::live::StoreError;
use yours_core::ports::platform::{Machines, Phase};
use yours_core::serves::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConnectionsCall {
    Connect,
    Disconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionsFault {
    /// The world has no database then.
    Fails,
}

#[derive(Default)]
struct State {
    now: BTreeMap<World, MachineId>,
    /// Connections in the memory of a machine that nobody may use.
    old: BTreeMap<MachineId, usize>,
}

/// The fake of `Connections`. A world gets the rows that `FakeFleet::copy_world`, `add_database` or
/// `disconnect` left in its machine. If there are none, it keeps the ones that `FakeLive` has for it.
pub struct FakeConnections {
    platform: Arc<FakePlatform>,
    live: Arc<FakeLive>,
    state: Mutex<State>,
    pub faults: Faults<ConnectionsCall, ConnectionsFault>,
}

fn failed(why: &str) -> StoreError {
    let why = why.to_owned();
    StoreError::Failed { why }
}

impl FakeConnections {
    pub fn new(platform: Arc<FakePlatform>, live: Arc<FakeLive>) -> Self {
        Self {
            platform,
            live,
            state: Mutex::default(),
            faults: Faults::default(),
        }
    }

    /// Connected since the start of the program.
    pub fn starts_with(&self, world: World, machine: MachineId) {
        lock(&self.state).now.insert(world, machine);
    }

    /// This machine holds a database with these rows.
    pub fn add_database(&self, machine: MachineId, rows: DatabasePoint) {
        self.live.leave_in(machine, rows);
    }

    /// One more connection in the memory of this machine.
    pub fn leave_a_connection(&self, machine: &MachineId) {
        *lock(&self.state).old.entry(machine.clone()).or_default() += 1;
    }

    pub fn old_ones(&self, machine: &MachineId) -> usize {
        lock(&self.state).old.get(machine).copied().unwrap_or(0)
    }

    /// The machine whose database this world has now.
    pub fn to(&self, world: &World) -> Option<MachineId> {
        lock(&self.state).now.get(world).cloned()
    }

    /// Whether a world has the database of this machine.
    pub fn has(&self, machine: &MachineId) -> bool {
        lock(&self.state).now.values().any(|its| its == machine)
    }

    /// How many worlds have a database.
    pub fn count(&self) -> usize {
        lock(&self.state).now.len()
    }

    /// The rows stay in the machine.
    fn cut(&self, state: &mut State, world: &World) {
        if let Some(earlier) = state.now.remove(world)
            && let Some(rows) = self.live.take_world(world)
        {
            self.live.leave_in(earlier, rows);
        }
    }
}

impl Connections for FakeConnections {
    fn connect<'a>(
        &'a self,
        world: &'a World,
        machine: &'a MachineId,
    ) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            let phase = self.platform.phase(machine).await;
            let mut state = lock(&self.state);
            self.cut(&mut state, world);
            if self.faults.take(&ConnectionsCall::Connect).is_some() {
                return Err(failed("a planned failure"));
            }
            if state.now.values().any(|its| its == machine) {
                return Err(failed("another world has this database"));
            }
            if phase != Ok(Phase::Running) {
                return Err(failed("the machine does not run"));
            }
            if let Some(rows) = self.live.take_from(machine) {
                self.live.start_from(&rows, world.clone());
            }
            state.old.remove(machine);
            state.now.insert(world.clone(), machine.clone());
            Ok(())
        })
    }

    fn disconnect<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            self.cut(&mut lock(&self.state), world);
            match self.faults.take(&ConnectionsCall::Disconnect) {
                Some(ConnectionsFault::Fails) => Err(failed("a planned failure")),
                None => Ok(()),
            }
        })
    }
}
