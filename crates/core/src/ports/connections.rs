//! Which database the data service talks to, in each world (spec 05, "Copy" and "Switch").

use crate::Answer;
use crate::ids::{MachineId, TestWorldId};
use crate::ports::fleet::{MadeFor, TestWorld};
use crate::ports::live::StoreError;
use crate::serves::World;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The other side of `LiveStore` and `ReleaseState`: they find the database of a world through this.
///
/// Both calls cut off what is running on an earlier machine of this world. They don't wait for it,
/// and they don't talk to that machine, because it may be gone. A call that is cut off says `Failed`
/// if its commit was not sent yet, and `Unknown` if it was. A call that was still waiting for its
/// turn never reaches the earlier machine.
///
/// After an error, `world` has no database. Call it again.
pub trait Connections: Send + Sync {
    /// From now on, `world` is the database in this machine. First it ends every connection that
    /// this database had in its memory, with what they had begun. Then it opens new ones, to this
    /// machine and no other. Done when none of ours to an earlier machine of this world is left.
    /// Repeating it does no harm.
    ///
    /// A machine that another world has is refused before anything in it is touched.
    fn connect<'a>(
        &'a self,
        world: &'a World,
        machine: &'a MachineId,
    ) -> Answer<'a, (), StoreError>;

    /// `world` has no database from now on: every call about it fails, and none goes to another
    /// world. For a world without one it is a success.
    fn disconnect<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError>;
}

/// The databases of the test worlds that one part of the program makes, runs in and removes.
///
/// `disconnect` goes before each `Retire::Worlds` for the same purpose: after every run, before a new try, and when
/// the work is undone.
pub struct TestDatabases {
    connections: Arc<dyn Connections>,
    /// One that was cut off in the middle, or that could not be let go, stays here until the next `disconnect`.
    /// After a restart of the program nothing is connected.
    ours: Mutex<Vec<(MadeFor, TestWorldId)>>,
}

impl TestDatabases {
    pub fn new(connections: Arc<dyn Connections>) -> Self {
        Self {
            connections,
            ours: Mutex::default(),
        }
    }

    fn ours(&self) -> MutexGuard<'_, Vec<(MadeFor, TestWorldId)>> {
        self.ours.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Right after `copy_world`: before this, `LiveStore` and `ReleaseState` know no database for the world. If its
    /// machine has the database of another world, such as the live one, that is an error and nothing in it is touched.
    pub async fn connect(&self, made_for: &MadeFor, world: &TestWorld) -> Result<(), StoreError> {
        // First, because a call that is cut off can have done it.
        self.ours().push((made_for.clone(), world.id.clone()));
        let id = World::Test(world.id.clone());
        self.connections.connect(&id, &world.database).await
    }

    /// All that were made for this. After an error the machines may go anyway, and the next call tries again.
    pub async fn disconnect(&self, made_for: &MadeFor) -> Result<(), StoreError> {
        let mut its = self.ours().clone();
        its.retain(|(of, _)| of == made_for);
        let mut ended = Ok(());
        for one in its {
            let world = World::Test(one.1.clone());
            match self.connections.disconnect(&world).await {
                Ok(()) => self.ours().retain(|other| *other != one),
                Err(error) => ended = Err(error),
            }
        }
        ended
    }
}
