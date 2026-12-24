//! Which database each world has, and how that changes while calls are running.

use super::pool::{Pool, failed, get};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::io::{AsyncRead, AsyncWrite};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;
use yours_core::serves::World;

/// The bytes to and from the database in a machine.
pub trait Tunnel: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Tunnel for T {}

/// The way to the database in a machine. It goes by the machine's ID and never by an address:
/// another machine can get the address of one that is gone, and then our password would go there.
pub trait Tunnels: Send + Sync {
    /// Called for each connection.
    fn open<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError>;

    fn login(&self, machine: &MachineId) -> Result<Login, StoreError>;
}

/// How we sign in to a database.
pub struct Login {
    pub user: String,
    pub password: Secret<String>,
    pub database: String,
}

struct Place {
    pool: Arc<Pool>,
    /// Before the old connections in its database are ended, only `connect` uses it.
    is_ready: bool,
}

/// The lock is held only for a few lines without an `await`.
#[derive(Default)]
pub struct Worlds(Mutex<BTreeMap<World, Place>>);

impl Worlds {
    /// Worlds whose databases stay the same.
    pub fn fixed(pools: BTreeMap<World, Arc<Pool>>) -> Self {
        let is_ready = true;
        let places = pools.into_iter();
        let places = places.map(|(world, pool)| (world, Place { pool, is_ready }));
        Self(Mutex::new(places.collect()))
    }

    fn places(&self) -> MutexGuard<'_, BTreeMap<World, Place>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A world we don't know is an error. It never gets the live database instead.
    pub fn pool(&self, world: &World) -> Result<Arc<Pool>, StoreError> {
        match self.places().get(world) {
            Some(place) if place.is_ready => Ok(place.pool.clone()),
            _ => Err(failed(
                "database",
                &format!("there is no database for {world:?}"),
            )),
        }
    }

    pub async fn disconnect(&self, world: &World) {
        let earlier = self.places().remove(world);
        if let Some(earlier) = earlier {
            earlier.pool.close().await;
        }
    }

    /// The earlier database is gone first, so an error at any place leaves the world without one.
    pub async fn connect(
        &self,
        tunnels: Arc<dyn Tunnels>,
        world: &World,
        machine: &MachineId,
    ) -> Result<(), StoreError> {
        self.disconnect(world).await;
        let login = tunnels.login(machine)?;
        let pool = Arc::new(Pool::in_machine(tunnels, machine, &login));
        if let Some(earlier) = self.reserve(world, &pool)? {
            earlier.close().await;
        }
        let ended = end_old_connections(&pool).await;
        self.decide(world, &pool, ended)
    }

    /// From here on, no other world gets this machine. Gives back what a call at the same moment
    /// has put there.
    fn reserve(&self, world: &World, pool: &Arc<Pool>) -> Result<Option<Arc<Pool>>, StoreError> {
        let mut places = self.places();
        let is_taken =
            |(other, place): (&World, &Place)| other != world && place.pool.is_same_database(pool);
        if places.iter().any(is_taken) {
            return Err(failed("database", "another world has it"));
        }
        let place = Place {
            pool: pool.clone(),
            is_ready: false,
        };
        Ok(places.insert(world.clone(), place).map(|place| place.pool))
    }

    fn decide(
        &self,
        world: &World,
        pool: &Arc<Pool>,
        ended: Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let mut places = self.places();
        let ours = places.get_mut(world);
        let Some(place) = ours.filter(|place| Arc::ptr_eq(&place.pool, pool)) else {
            return Err(failed("connect", "the world was moved again"));
        };
        match ended {
            Ok(()) => place.is_ready = true,
            Err(_) => drop(places.remove(world)),
        }
        ended
    }
}

/// A copy begins with the memory of the database that it was made from. The connections in there
/// hold their locks, and nobody may use them.
///
/// `usesysid` is there for everything that somebody signed in for, and not for the server's own
/// work. If one belongs to another user, the server refuses to end it, and that is an error: its
/// locks would stay. Each call waits at most so many milliseconds until the process is gone, and
/// with it its locks.
const END: &str = "SELECT count(pg_terminate_backend(pid, 5000)) FROM pg_stat_activity
    WHERE datname = current_database() AND usesysid IS NOT NULL AND pid <> pg_backend_pid()";
const LEFT: &str = "SELECT count(*) AS others FROM pg_stat_activity
    WHERE datname = current_database() AND usesysid IS NOT NULL AND pid <> pg_backend_pid()";

/// Two transactions, because within one the server shows the same list again.
async fn end_old_connections(pool: &Arc<Pool>) -> Result<(), StoreError> {
    let tx = pool.read().await?;
    let ended = tx.rows("end the old connections", END, &[]).await;
    tx.undo().await;
    ended?;
    let tx = pool.read().await?;
    let left = tx.row("look for old connections", LEFT, &[]).await;
    tx.undo().await;
    let left = left?.ok_or_else(|| failed("old connections", "no answer"))?;
    match get::<i64>(&left, "others")? {
        0 => Ok(()),
        left => Err(failed("old connections", &format!("{left} are left"))),
    }
}
