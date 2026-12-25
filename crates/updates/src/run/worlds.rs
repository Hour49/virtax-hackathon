//! The test worlds of an update: made from the copy, brought to the right release, and thrown away.

use super::Updates;
use crate::copy::WorldFailed;
use yours_core::access::PersonAccess;
use yours_core::formats::check::Check;
use yours_core::ids::{OperationId, PersonId, PointId, UpdateId};
use yours_core::ports::fleet::{FleetError, MadeFor, Retire, TestWorld};
use yours_core::ports::live::{AccessChange, ChangeError, StoreError, Switch};
use yours_core::ports::updates::NewRelease;
use yours_core::serves::{Serves, World};
use yours_core::version::UpdateRecord;

/// An app that can run in a test world.
#[derive(Debug, Clone)]
pub(super) struct App {
    pub point: PointId,
    pub serves: Serves,
}

/// Whose data a test world has (spec 05, "Which data a test has").
#[derive(Debug, Clone)]
pub(super) enum Data<'a> {
    /// The copy of the live data. The release is as in the live system.
    Live,
    /// The same copy, and then this release makes its changes and is live there.
    Changed(&'a NewRelease),
    /// This point of an invented school. It is on its release already.
    School(PointId),
}

impl Data<'_> {
    /// For the owner.
    pub fn words(&self) -> &'static str {
        match self {
            Self::Live | Self::Changed(_) => "the copy of the live data",
            Self::School(_) => "the invented school",
        }
    }

    /// Every world has a copy of one of the two.
    fn copied(&self) -> &'static str {
        match self {
            Self::Live | Self::Changed(_) => "the live school",
            Self::School(_) => "the invented school",
        }
    }
}

pub(super) struct Wanted<'a> {
    pub app: App,
    /// Whoever opens it. They use the version that runs there.
    pub people: Vec<PersonId>,
    pub data: Data<'a>,
}

/// Nothing is left of it, or `recover` finds it.
#[derive(Debug, thiserror::Error)]
pub(super) enum NoWorld {
    #[error("the app of a test world cannot start: {why}")]
    CannotStart { serves: Serves, why: String },
    #[error("the app of a test world was not ready in time")]
    NotReady { serves: Serves },
    /// The platform or the fleet did not say what became of the machine. An app that ends its own machine
    /// looks the same.
    #[error("the app of a test world did not start: {why}")]
    NotStarted { serves: Serves, why: String },
    #[error("a database change of the new release failed: {why}")]
    DatabaseChange { why: String },
    #[error("a check is about somebody who is not in the copy of {school}")]
    NobodyThere { school: &'static str },
    #[error("there is no test world: {why}")]
    Ours { why: String },
}

fn ours(why: impl ToString) -> NoWorld {
    let why = why.to_string();
    NoWorld::Ours { why }
}

fn not_made(error: WorldFailed, serves: &Serves) -> NoWorld {
    let serves = serves.clone();
    match error {
        WorldFailed::Fleet(FleetError::CannotStart { why }) => NoWorld::CannotStart { serves, why },
        WorldFailed::Fleet(FleetError::StillStarting) => NoWorld::NotReady { serves },
        // `NotBuilt`: so the fleet names a machine that is gone before it is ready, too.
        WorldFailed::Fleet(error @ (FleetError::NotBuilt | FleetError::Platform(_))) => {
            let why = error.to_string();
            NoWorld::NotStarted { serves, why }
        }
        WorldFailed::Fleet(FleetError::Full | FleetError::OtherBase | FleetError::Ledger(_))
        | WorldFailed::NoPoint
        | WorldFailed::NotACopy
        | WorldFailed::NotPaused
        | WorldFailed::Points(_)
        | WorldFailed::Store(_)
        | WorldFailed::Ledger(_) => ours(error),
    }
}

/// Everybody who does something in these checks.
pub(crate) fn people_of<'a>(checks: impl IntoIterator<Item = &'a Check>) -> Vec<PersonId> {
    let scenes = checks.into_iter().flat_map(|check| check.scenes.as_slice());
    let mut people: Vec<_> = scenes.map(|scene| scene.person.clone()).collect();
    people.sort();
    people.dedup();
    people
}

impl Updates {
    /// Every test world of this update, also one that nobody can name.
    pub(super) async fn retire_worlds(&self, update: &UpdateId) -> Result<(), FleetError> {
        let worlds = Retire::Worlds(MadeFor::Update(update.clone()));
        self.parts.fleet.retire(&worlds).await
    }

    pub(super) async fn world(
        &self,
        record: &UpdateRecord,
        wanted: &Wanted<'_>,
    ) -> Result<TestWorld, NoWorld> {
        let App { point, serves } = &wanted.app;
        let (copier, update) = (&self.parts.copier, &record.id);
        let world = match &wanted.data {
            Data::Live | Data::Changed(_) => copier.world(update, point, serves).await,
            Data::School(school) => {
                let world = copier.world_of_a_school(update, point, serves, school);
                world.await
            }
        };
        let world = match world.map_err(|error| not_made(error, serves)) {
            Err(error @ NoWorld::NotReady { .. }) => {
                // It goes on starting, and nobody can name it. If this fails, the next call does it.
                let _ = self.retire_worlds(&record.id).await;
                return Err(error);
            }
            made => made?,
        };
        let id = World::Test(world.id.clone());
        if let Err(error) = self.make_ready(record, wanted, &id).await {
            // If this fails too, the next call finds it: it is made for this update.
            let _ = self.parts.copier.drop_world(&world.id).await;
            return Err(error);
        }
        Ok(world)
    }

    /// A world of its own for each, in this order. All or none.
    pub(super) async fn worlds(
        &self,
        record: &UpdateRecord,
        all: &[Wanted<'_>],
    ) -> Result<Vec<TestWorld>, NoWorld> {
        let mut made = Vec::new();
        for wanted in all {
            match self.world(record, wanted).await {
                Ok(world) => made.push(world),
                Err(error) => {
                    // As above.
                    let _ = self.drop_worlds(&made).await;
                    return Err(error);
                }
            }
        }
        Ok(made)
    }

    /// After a failure the next call removes what is left.
    pub(super) async fn drop_worlds(&self, worlds: &[TestWorld]) -> Result<(), WorldFailed> {
        for world in worlds {
            self.parts.copier.drop_world(&world.id).await?;
        }
        Ok(())
    }

    async fn make_ready(
        &self,
        record: &UpdateRecord,
        wanted: &Wanted<'_>,
        world: &World,
    ) -> Result<(), NoWorld> {
        let is_switched = if let Data::Changed(new) = wanted.data {
            self.change_the_data(record, new, wanted, world).await?;
            true
        } else {
            false
        };
        let opened = self.parts.release.open_gate(world).await;
        opened.map_err(ours)?;
        if is_switched {
            return Ok(());
        }
        // Without a switch. Nobody can be moved while the gate is closed.
        let to = AccessChange::MoveTo(wanted.app.serves.app_version());
        for person in &wanted.people {
            let now = self.parts.clock.now();
            let moved = self.parts.live.change_access(world, person, &to, now);
            moved.await.map_err(|error| match error {
                ChangeError::NoSuchPerson => NoWorld::NobodyThere {
                    school: wanted.data.copied(),
                },
                ChangeError::GateClosed
                | ChangeError::NotAllowed(_)
                | ChangeError::TooManyRecords
                | ChangeError::Store(_) => ours(error),
            })?;
        }
        Ok(())
    }

    /// As the switch does it in the live database. The test people get the version that runs there, and
    /// everybody else keeps theirs.
    async fn change_the_data(
        &self,
        record: &UpdateRecord,
        new: &NewRelease,
        wanted: &Wanted<'_>,
        world: &World,
    ) -> Result<(), NoWorld> {
        let changed = self.parts.release.migrate(world, &new.migrations).await;
        changed.map_err(|error| match error {
            StoreError::Refused { why } => NoWorld::DatabaseChange { why },
            StoreError::Failed { .. } | StoreError::Unknown { .. } | StoreError::Damaged { .. } => {
                ours(error)
            }
        })?;
        let everyone = self.parts.live.everyone(world).await.map_err(ours)?;
        let is_there = |person: &PersonId| everyone.iter().any(|(id, _)| id == person);
        if !wanted.people.iter().all(is_there) {
            return Err(NoWorld::NobodyThere {
                school: wanted.data.copied(),
            });
        }
        let goes_to = |(person, access): (PersonId, PersonAccess)| {
            let version = if wanted.people.contains(&person) {
                wanted.app.serves.app_version()
            } else {
                access.version().clone()
            };
            (person, version)
        };
        let switch = Switch {
            operation: OperationId::random(&*self.parts.ids),
            from: record.from.clone(),
            to: record.to.clone(),
            people: everyone.into_iter().map(goes_to).collect(),
        };
        let switched = self.parts.release.switch(world, &switch).await;
        switched.map_err(ours)
    }
}
