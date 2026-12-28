//! The store: the save transaction, the gate, the access row and extras. It serves contract v1, and v2
//! as soon as the data has been changed (`crate::v2`).
//!
//! Each call is one transaction. What happens inside is in the module of its subject.

pub(crate) mod access;
mod accounts;
pub(crate) mod extras;
mod me;
pub(crate) mod migrate;
#[cfg(test)]
mod places_tests;
pub(crate) mod pool;
#[cfg(test)]
mod read_slow;
mod reads;
pub(crate) mod release;
pub(crate) mod repeats;
mod rights;
pub(crate) mod saves;
pub mod school;
#[cfg(test)]
mod school_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod waits_tests;
mod worlds;

pub use worlds::{Login, Tunnel, Tunnels};

use crate::app::Apps;
use crate::v2::{Asked, Contract as ClassAppContract};
use pool::Pool;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use worlds::Worlds;
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Role};
use yours_core::app::{AppRead, AppWrite, Contracts};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::formats::release::{ContractName, Migration};
use yours_core::ids::{ExtraKey, FamilyId, Hash, JobId, MachineId, PersonId, SaveStep};
use yours_core::ports::app_store::AppStore;
use yours_core::ports::connections::Connections;
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, Job, LiveRelease, LiveStore, Names, ReleaseState,
    Saved, Session, StoreError, Switch, SwitchError,
};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::time::Time;

/// How long closing the gate may take in all (spec 05, "Copy").
const PAUSE_LIMIT: Duration = Duration::from_secs(5);

/// The live database and the copies of test worlds, each with its own connections.
pub struct Postgres {
    worlds: Worlds,
    /// Without it, every world keeps the database that it had at the start.
    tunnels: Option<Arc<dyn Tunnels>>,
    pause_limit: Duration,
    /// Without it, the store has the class app.
    app: Option<Arc<Apps>>,
}

/// One transaction: commit if the step went well, undo it if not.
macro_rules! write {
    ($pool:expr, |$tx:ident| $step:expr) => {
        Box::pin(async move {
            let $tx = $pool?.write().await?;
            let result = $step.await;
            $tx.finish(result).await
        })
    };
}

/// One transaction that never changes anything.
macro_rules! read {
    ($pool:expr, $kind:ident, |$tx:ident| $step:expr) => {
        Box::pin(async move {
            let $tx = $pool?.$kind().await?;
            let result = $step.await;
            $tx.undo().await;
            result
        })
    };
}

impl Postgres {
    /// Trusted configuration binds each world to its own database. It opens a connection to each,
    /// so that a wrong setting shows at the start.
    pub async fn connect(databases: Vec<(World, Secret<String>)>) -> Result<Self, StoreError> {
        let mut worlds: BTreeMap<World, Arc<Pool>> = BTreeMap::new();
        for (world, settings) in databases {
            let pool = Pool::new(&settings)?;
            if worlds.values().any(|other| other.is_same_database(&pool)) {
                return Err(StoreError::Failed {
                    why: format!("{world:?} has the same database as another world"),
                });
            }
            if worlds.insert(world.clone(), Arc::new(pool)).is_some() {
                return Err(StoreError::Failed {
                    why: format!("{world:?} has two databases"),
                });
            }
        }
        for pool in worlds.values() {
            pool.read().await?.undo().await;
        }
        Ok(Self {
            worlds: Worlds::fixed(worlds),
            tunnels: None,
            pause_limit: PAUSE_LIMIT,
            app: None,
        })
    }

    /// No world has a database yet: `Connections` gives them theirs.
    pub fn on_machines(tunnels: Arc<dyn Tunnels>) -> Self {
        Self {
            worlds: Worlds::default(),
            tunnels: Some(tunnels),
            pause_limit: PAUSE_LIMIT,
            app: None,
        }
    }

    /// The databases have the tables of this app package, and not those of the class app.
    pub fn with_app(mut self, contracts: impl Into<Contracts>) -> Self {
        self.app = Some(Arc::new(Apps::new(contracts.into())));
        self
    }

    fn app(&self) -> Result<&Apps, StoreError> {
        let app = self.app.as_deref();
        app.ok_or_else(|| pool::failed("the app", "this store has the class app"))
    }

    fn pool(&self, world: &World) -> Result<Arc<Pool>, StoreError> {
        self.worlds.pool(world)
    }
}

impl Names for Postgres {
    fn names<'a>(&'a self, world: &'a World) -> Answer<'a, BTreeMap<PersonId, String>, StoreError> {
        let app = self.app.as_deref();
        read!(self.pool(world), read, |tx| async {
            match app {
                Some(app) => crate::app::names(&tx, app).await,
                None => rights::names(&tx).await,
            }
        })
    }
}

impl AppStore for Postgres {
    fn made_for<'a>(&'a self, world: &'a World) -> Answer<'a, Hash, StoreError> {
        read!(self.pool(world), read, |tx| crate::app::made_for(&tx))
    }

    fn read_app<'a>(
        &'a self,
        from: &'a Arrived,
        contract: &'a ContractName,
        read: &'a AppRead,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        Box::pin(async move {
            let app = self.app()?;
            let tx = self.pool(from.world())?.read().await?;
            let result = crate::app::read(&tx, app, from, contract, read, now).await;
            tx.undo().await;
            result
        })
    }

    fn save_app<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        contract: &'a ContractName,
        write: &'a AppWrite,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        Box::pin(async move {
            let app = self.app()?;
            let tx = self.pool(from.world())?.write().await?;
            let sent = crate::app::Sent {
                step,
                contract,
                write,
            };
            let result = crate::app::save(&tx, app, from, sent, now).await;
            tx.finish(result).await
        })
    }
}

impl LiveStore for Postgres {
    fn read<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a Read,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        read!(self.pool(from.world()), read, |tx| reads::read(
            &tx,
            from,
            ClassAppContract::V1,
            read,
            now
        ))
    }

    fn save<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        write!(self.pool(from.world()), |tx| saves::save(
            &tx,
            from,
            step,
            Asked::V1(write),
            now
        ))
    }

    fn read_v2<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a class_app_v2::Read,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        read!(self.pool(from.world()), read, |tx| reads::read(
            &tx,
            from,
            ClassAppContract::V2,
            read,
            now
        ))
    }

    fn save_v2<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a class_app_v2::Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        write!(self.pool(from.world()), |tx| saves::save(
            &tx,
            from,
            step,
            Asked::V2(write),
            now
        ))
    }

    fn record<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        read!(self.pool(world), read, |tx| extras::find(
            &tx, person, record, None
        ))
    }

    fn records<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        family: &'a FamilyId,
    ) -> Answer<'a, Vec<ExtraKey>, StoreError> {
        read!(self.pool(world), read, |tx| extras::keys(
            &tx, person, family
        ))
    }

    fn role<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<Role>, StoreError> {
        let app = self.app.as_deref();
        read!(self.pool(world), read, |tx| async {
            match app {
                Some(app) => crate::app::role(&tx, app, person).await,
                None => rights::look(&tx, person).await,
            }
        })
    }

    fn access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<PersonAccess>, StoreError> {
        read!(self.pool(world), read, |tx| access::look(&tx, person))
    }

    fn everyone<'a>(
        &'a self,
        world: &'a World,
    ) -> Answer<'a, Vec<(PersonId, PersonAccess)>, StoreError> {
        read!(self.pool(world), read, |tx| access::everyone(&tx))
    }

    fn change_access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        change: &'a AccessChange,
        now: Time,
    ) -> Answer<'a, PersonAccess, ChangeError> {
        write!(self.pool(world), |tx| access::change(
            &tx, person, change, now
        ))
    }

    fn add_session<'a>(&'a self, session: &'a Session) -> Answer<'a, (), StoreError> {
        write!(self.pool(&World::Live), |tx| accounts::add_session(
            &tx, session
        ))
    }

    fn session<'a>(
        &'a self,
        key: &'a Secret<String>,
        now: Time,
    ) -> Answer<'a, Option<Session>, StoreError> {
        read!(self.pool(&World::Live), read, |tx| accounts::session(
            &tx, key, now
        ))
    }

    fn end_session<'a>(&'a self, key: &'a Secret<String>) -> Answer<'a, (), StoreError> {
        write!(self.pool(&World::Live), |tx| accounts::end_session(
            &tx, key
        ))
    }

    fn add_job<'a>(&'a self, job: &'a Job) -> Answer<'a, (), StoreError> {
        write!(self.pool(&World::Live), |tx| accounts::add_job(&tx, job))
    }

    fn waiting_jobs(&self) -> Answer<'_, Vec<Job>, StoreError> {
        read!(self.pool(&World::Live), read, |tx| accounts::waiting_jobs(
            &tx
        ))
    }

    fn finish_job<'a>(&'a self, job: &'a JobId) -> Answer<'a, (), StoreError> {
        write!(self.pool(&World::Live), |tx| accounts::finish_job(&tx, job))
    }
}

/// `live` and `gate` take locks, so they need a transaction that may write.
impl ReleaseState for Postgres {
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        read!(self.pool(world), write, |tx| release::lock_live(&tx))
    }

    fn gate<'a>(&'a self, world: &'a World) -> Answer<'a, Gate, StoreError> {
        read!(self.pool(world), write, |tx| release::hold_gate(&tx))
    }

    fn close_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        Box::pin(async move { release::close_gate(&self.pool(world)?, self.pause_limit).await })
    }

    fn open_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        write!(self.pool(world), |tx| release::set_gate(&tx, Gate::Open))
    }

    fn migrate<'a>(
        &'a self,
        world: &'a World,
        migrations: &'a [Migration],
    ) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            migrate::migrate(&self.pool(world)?, self.app.as_deref(), migrations).await
        })
    }

    fn switch<'a>(&'a self, world: &'a World, switch: &'a Switch) -> Answer<'a, (), SwitchError> {
        write!(self.pool(world), |tx| release::switch(&tx, switch))
    }
}

impl Connections for Postgres {
    fn connect<'a>(
        &'a self,
        world: &'a World,
        machine: &'a MachineId,
    ) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            let tunnels = self.tunnels.clone().ok_or_else(|| StoreError::Failed {
                why: "the databases of this store are fixed".to_owned(),
            })?;
            self.worlds.connect(tunnels, world, machine).await
        })
    }

    fn disconnect<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            self.worlds.disconnect(world).await;
            Ok(())
        })
    }
}
