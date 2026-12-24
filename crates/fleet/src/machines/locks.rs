//! Locks with names. Whoever works on a machine takes its name alone, and shares the names of what
//! it belongs to, so that a retirement can stop everybody at once.
//!
//! The order of `Name` is the order in which they are taken. Nobody waits for a name while holding a
//! later one, so nobody can wait in a circle. `try_take` never waits.

use super::coordinator::lock;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tokio::sync::RwLock;
use yours_core::ids::{PointId, ReleaseId, TestWorldId, UpdateId, VersionId};
use yours_core::machine::{MachineRecord, Purpose};
use yours_core::ports::fleet::MadeFor;
use yours_core::serves::{Serves, World};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Name {
    /// All test worlds of an update, or of the check of a wish.
    WorldsOfUpdate(UpdateId),
    WorldsOfCheck(VersionId),
    School(PointId),
    Release(ReleaseId),
    Version(VersionId),
    World(TestWorldId),
    /// The machine for this.
    App(World, Serves),
}

impl From<&MadeFor> for Name {
    fn from(made_for: &MadeFor) -> Self {
        match made_for {
            MadeFor::Update(update) => Self::WorldsOfUpdate(update.clone()),
            MadeFor::Check(version) => Self::WorldsOfCheck(version.clone()),
        }
    }
}

impl From<&Serves> for Name {
    fn from(serves: &Serves) -> Self {
        match serves {
            Serves::Everyone { release } => Self::Release(release.clone()),
            Serves::Shared { version } | Serves::Private { version, .. } => {
                Self::Version(version.clone())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Mode {
    Shared,
    Alone,
}

/// Which names, and how. An operation has them in its plan too.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<(Name, Mode)>", into = "Vec<(Name, Mode)>")]
pub(super) struct Names(BTreeMap<Name, Mode>);

impl From<Vec<(Name, Mode)>> for Names {
    fn from(names: Vec<(Name, Mode)>) -> Self {
        Self(names.into_iter().collect())
    }
}

impl From<Names> for Vec<(Name, Mode)> {
    fn from(names: Names) -> Self {
        names.0.into_iter().collect()
    }
}

impl Names {
    pub fn alone(names: impl IntoIterator<Item = Name>) -> Self {
        Self(names.into_iter().map(|name| (name, Mode::Alone)).collect())
    }

    pub fn and_shared(mut self, name: Name) -> Self {
        self.0.insert(name, Mode::Shared);
        self
    }

    /// For a request to this machine, and everything else that is done to it alone.
    pub fn of_app(world: &World, serves: &Serves) -> Self {
        let app = Name::App(world.clone(), serves.clone());
        Self::alone([app]).and_shared(serves.into())
    }

    pub fn of(row: &MachineRecord) -> Self {
        match (&row.purpose, &row.world) {
            (Purpose::App(serves), world) => Self::of_app(world, serves),
            (Purpose::Database | Purpose::Workspace { .. }, World::Test(id)) => {
                Self::alone([Name::World(id.clone())])
            }
            // The fleet makes no such machine.
            (Purpose::Database | Purpose::Workspace { .. }, World::Live) => Self::default(),
        }
    }

    /// For what is done to all of these machines at once.
    pub fn of_all<'a>(rows: impl IntoIterator<Item = &'a MachineRecord>) -> Self {
        Self(rows.into_iter().flat_map(|row| Self::of(row).0).collect())
    }

    pub fn has(&self, name: &Name) -> bool {
        self.0.contains_key(name)
    }

    pub fn is_in(&self, other: &Self) -> bool {
        self.0.keys().all(|name| other.has(name))
    }

    /// Could they not be held at the same time?
    pub fn meet(&self, other: &Self) -> bool {
        self.0.iter().any(|(name, mode)| {
            let other = other.0.get(name);
            other.is_some_and(|other| [*mode, *other].contains(&Mode::Alone))
        })
    }
}

#[derive(Default)]
pub(super) struct Locks {
    /// Only those that somebody has or waits for.
    table: Mutex<BTreeMap<Name, Arc<RwLock<()>>>>,
}

/// Gives everything back when it is dropped.
#[derive(Default)]
pub(super) struct Held {
    names: Names,
    guards: Vec<Box<dyn Send + Sync>>,
}

impl Held {
    pub fn names(&self) -> &Names {
        &self.names
    }

    fn put(&mut self, name: Name, mode: Mode, guard: Box<dyn Send + Sync>) {
        self.names.0.insert(name, mode);
        self.guards.push(guard);
    }
}

impl Locks {
    fn find(&self, name: &Name) -> Arc<RwLock<()>> {
        let mut table = lock(&self.table);
        table.retain(|_, lock| Arc::strong_count(lock) > 1);
        table.entry(name.clone()).or_default().clone()
    }

    pub async fn take(&self, names: Names) -> Held {
        let mut held = Held::default();
        self.add(&mut held, names).await;
        held
    }

    /// `more` must come after everything that is held.
    pub async fn add(&self, held: &mut Held, more: Names) {
        let last = held.names.0.last_key_value().map(|(name, _)| name);
        debug_assert!(
            more.0
                .first_key_value()
                .is_none_or(|(name, _)| Some(name) > last)
        );
        for (name, mode) in more.0 {
            let lock = self.find(&name);
            let guard: Box<dyn Send + Sync> = match mode {
                Mode::Shared => Box::new(lock.read_owned().await),
                Mode::Alone => Box::new(lock.write_owned().await),
            };
            held.put(name, mode, guard);
        }
    }

    /// `None`: somebody is working there.
    pub fn try_take(&self, names: Names) -> Option<Held> {
        let mut held = Held::default();
        for (name, mode) in names.0 {
            let lock = self.find(&name);
            let guard: Box<dyn Send + Sync> = match mode {
                Mode::Shared => Box::new(lock.try_read_owned().ok()?),
                Mode::Alone => Box::new(lock.try_write_owned().ok()?),
            };
            held.put(name, mode, guard);
        }
        Some(held)
    }
}
