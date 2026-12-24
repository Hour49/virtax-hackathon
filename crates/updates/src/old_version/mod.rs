//! Does an old version still work with the new data, beside the new app (spec 05, "Is the old version
//! still safe?")?

mod texts;

use crate::copy::{Copier, WorldFailed};
use crate::crawl::{Shows, look_around};
use crate::run::asking::{Question, Says, says};
use crate::run::new_app::owner_checks;
use crate::run::worlds::people_of;
use std::collections::BTreeSet;
use std::sync::Arc;
use texts::{Shown, typed};
use yours_core::Answer;
use yours_core::ids::{MachineId, OperationId, PersonId, PointId, UpdateId, VersionId};
use yours_core::ports::fleet::{
    Fleet, FleetError, MadeFor, Retire, SecondApp, SecondMachine, TestWorld,
};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{
    AccessChange, ChangeError, LiveStore, ReleaseState, StoreError, Switch,
};
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::updates::{NewRelease, OldWithNew, ReleaseError, Releases};
use yours_core::ports::versions::{CheckError, Checks, Observations, VisitError};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{Build, OldVersionSafety, VersionRecord};

/// Texts of the owner's checks that are shorter prove nothing: they could stand on a page by chance.
pub const SHORTEST_TEXT: usize = 8;

pub struct Parts {
    pub ledger: Arc<dyn Ledger>,
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub fleet: Arc<dyn Fleet>,
    /// For the checks of the release that the old version was built for.
    pub releases: Arc<dyn Releases>,
    pub checks: Arc<dyn Checks>,
    pub observations: Arc<dyn Observations>,
    /// The one of the run.
    pub copier: Arc<Copier>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

/// The real side of the port.
pub struct Mixed {
    parts: Parts,
}

impl Mixed {
    pub fn new(parts: Parts) -> Self {
        Self { parts }
    }
}

impl OldWithNew for Mixed {
    fn test<'a>(
        &'a self,
        update: &'a UpdateId,
        old: &'a VersionRecord,
        release: &'a NewRelease,
    ) -> Answer<'a, Option<OldVersionSafety>, CheckError> {
        Box::pin(async move {
            match self.both_halves(update, old, release).await {
                Ok(()) => Ok(Some(OldVersionSafety::Safe)),
                Err(Stop::Unsafe) => Ok(Some(OldVersionSafety::Unsafe)),
                Err(Stop::Unknown) => Ok(None),
                Err(Stop::Failed(error)) => Err(error.into()),
            }
        })
    }
}

/// Why the test ends before its end.
enum Stop {
    Unsafe,
    /// Nobody knows whose fault it is.
    Unknown,
    /// Passed on as it is. The run knows what a machine that is gone means.
    Failed(VisitError),
}

fn ours(why: impl ToString) -> Stop {
    let why = why.to_string();
    Stop::Failed(StoreError::Failed { why }.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum App {
    Old,
    New,
}

/// What does not change between the two halves.
struct Plan<'a> {
    update: &'a UpdateId,
    release: &'a NewRelease,
    new_app: PointId,
    old_app: SecondApp,
    of_old: Vec<Question>,
    of_new: Vec<Question>,
    people: Vec<PersonId>,
}

impl Plan<'_> {
    fn questions(&self, app: App) -> &[Question] {
        match app {
            App::Old => &self.of_old,
            App::New => &self.of_new,
        }
    }
}

/// A world with both apps.
struct Both {
    /// Its `app` is the new one.
    new: TestWorld,
    /// The same world for the checks of the old version.
    old: TestWorld,
}

impl Both {
    fn of(&self, app: App) -> &TestWorld {
        match app {
            App::Old => &self.old,
            App::New => &self.new,
        }
    }
}

impl Mixed {
    async fn both_halves(
        &self,
        update: &UpdateId,
        old: &VersionRecord,
        release: &NewRelease,
    ) -> Result<(), Stop> {
        let plan = self.plan(update, old, release).await?;
        // What an app showed before anything was typed. It proves nothing in either half.
        let mut before = BTreeSet::new();
        for first in [App::Old, App::New] {
            let world = self.world(&plan).await?;
            let ended = self.half(&plan, &world, first, &mut before).await;
            // Without this there is no answer. The end of the update finds the world.
            let dropped = self.parts.copier.drop_world(&world.new.id).await;
            dropped.map_err(ours)?;
            ended?;
        }
        Ok(())
    }

    /// `Unsafe` before any machine starts, if it can't work or nobody can say what it has to do.
    async fn plan<'a>(
        &self,
        update: &'a UpdateId,
        old: &VersionRecord,
        release: &'a NewRelease,
    ) -> Result<Plan<'a>, Stop> {
        let build = build_of(old)?;
        let its_release = match self.parts.releases.release(&build.release).await {
            Ok(its_release) => its_release,
            Err(ReleaseError::Missing) => return Err(Stop::Unsafe),
            Err(error @ (ReleaseError::Damaged { .. } | ReleaseError::Failed { .. })) => {
                return Err(ours(error));
            }
        };
        let contract = its_release.contract;
        if release.contract != contract && !release.keeps.contains(&contract) {
            return Err(Stop::Unsafe);
        }

        let mut of_old = vec![question(old, build)];
        let mut above = &old.parent;
        let mut row;
        while let AppVersion::Wish(id) = above {
            row = self.row(id).await?;
            of_old.push(question(&row, build_of(&row)?));
            above = &row.parent;
        }
        of_old.extend(owner_checks(&its_release));
        let of_new = owner_checks(release);
        let base = self.parts.ledger.base(&release.id).await.map_err(ours)?;
        let base = base.ok_or_else(|| ours("the new release has no clean point"))?;
        Ok(Plan {
            update,
            release,
            new_app: base.point,
            old_app: SecondApp {
                app: build.clean_point.clone(),
                serves: Serves::Shared {
                    version: old.id.clone(),
                },
            },
            people: people_of(of_old.iter().chain(&of_new).map(|one| &one.check)),
            of_old,
            of_new,
        })
    }

    async fn row(&self, id: &VersionId) -> Result<VersionRecord, Stop> {
        let row = self.parts.ledger.version(id).await.map_err(ours)?;
        row.ok_or_else(|| ours("a version that the old one is built on is not in the ledger"))
    }

    /// With the new data and the new release, and the gate is open. After an error nothing of it is left,
    /// or the end of the update finds it.
    async fn world(&self, plan: &Plan<'_>) -> Result<Both, Stop> {
        let serves = Serves::Everyone {
            release: plan.release.id.clone(),
        };
        let (app, beside) = (&plan.new_app, plan.old_app.clone());
        let copier = &self.parts.copier;
        let made = copier.world_beside(plan.update, app, &serves, beside);
        let world = match made.await {
            Ok(world) => world,
            Err(error) => return Err(self.not_made(plan.update, error).await),
        };
        let ready = match &world.beside {
            Some(SecondMachine { app, .. }) => self.make_ready(plan, &world).await.map(|()| app),
            None => Err(ours("the test world has no second app")),
        };
        match ready {
            Ok(app) => Ok(Both {
                old: TestWorld {
                    app: app.clone(),
                    beside: None,
                    ..world.clone()
                },
                new: world,
            }),
            Err(stop) => {
                let dropped = self.parts.copier.drop_world(&world.id).await;
                Err(dropped.err().map_or(stop, ours))
            }
        }
    }

    /// Nobody can name what the fleet may have made, so all worlds of this update go. This is the only one.
    async fn not_made(&self, update: &UpdateId, error: WorldFailed) -> Stop {
        if error == WorldFailed::NotACopy {
            // It has the live database.
            return ours(error);
        }
        let worlds = Retire::Worlds(MadeFor::Update(update.clone()));
        if let Err(error) = self.parts.fleet.retire(&worlds).await {
            return ours(error);
        }
        match error {
            WorldFailed::Fleet(FleetError::CannotStart { .. } | FleetError::StillStarting) => {
                Stop::Unknown
            }
            WorldFailed::Fleet(
                FleetError::Full
                | FleetError::NotBuilt
                | FleetError::OtherBase
                | FleetError::Platform(_)
                | FleetError::Ledger(_),
            )
            | WorldFailed::NoPoint
            | WorldFailed::NotACopy
            | WorldFailed::NotPaused
            | WorldFailed::Points(_)
            | WorldFailed::Store(_)
            | WorldFailed::Ledger(_) => ours(error),
        }
    }

    /// As after a real update in which the test people keep the old version.
    async fn make_ready(&self, plan: &Plan<'_>, world: &TestWorld) -> Result<(), Stop> {
        let world = World::Test(world.id.clone());
        let (state, live) = (&self.parts.release, &self.parts.live);
        let changes = &plan.release.migrations;
        state.migrate(&world, changes).await.map_err(ours)?;
        let everyone = live.everyone(&world).await.map_err(ours)?;
        let switch = Switch {
            operation: OperationId::random(&*self.parts.ids),
            from: state.live(&world).await.map_err(ours)?.release,
            to: plan.release.id.clone(),
            people: everyone
                .into_iter()
                .map(|(person, access)| (person, access.version().clone()))
                .collect(),
        };
        state.switch(&world, &switch).await.map_err(ours)?;
        state.open_gate(&world).await.map_err(ours)?;
        let to = AccessChange::MoveTo(plan.old_app.serves.app_version());
        for person in &plan.people {
            let now = self.parts.clock.now();
            let moved = live.change_access(&world, person, &to, now).await;
            moved.map_err(|error| match error {
                // A check is about somebody who is not in the copy.
                ChangeError::NoSuchPerson => Stop::Unknown,
                ChangeError::GateClosed
                | ChangeError::NotAllowed(_)
                | ChangeError::TooManyRecords
                | ChangeError::Store(_) => ours(error),
            })?;
        }
        Ok(())
    }

    /// `before` is filled in the first half.
    async fn half(
        &self,
        plan: &Plan<'_>,
        world: &Both,
        first: App,
        before: &mut BTreeSet<String>,
    ) -> Result<(), Stop> {
        let second = match first {
            App::Old => App::New,
            App::New => App::Old,
        };
        if first == App::Old {
            let mut all = typed(&plan.of_old, &plan.of_old);
            all.extend(typed(&plan.of_new, &plan.of_old));
            for app in [App::Old, App::New] {
                let shown = self.look(plan, world, app, &all).await?;
                before.extend(shown.to_anybody().cloned());
            }
        }
        // It passed these before, and nobody has done anything here yet.
        let blames_nobody = first == App::New;
        self.ask(plan, world, first, blames_nobody).await?;

        let mut texts = typed(plan.questions(first), &plan.of_old);
        texts.retain(|text| !before.contains(text));
        let by_first = self.look(plan, world, first, &texts).await?;
        let by_second = self.look(plan, world, second, &texts).await?;
        if by_first != by_second || by_first.to_anybody().next().is_none() {
            return Err(Stop::Unsafe);
        }
        self.ask(plan, world, second, false).await
    }

    /// All checks of this app, until one does not pass.
    async fn ask(
        &self,
        plan: &Plan<'_>,
        world: &Both,
        app: App,
        blames_nobody: bool,
    ) -> Result<(), Stop> {
        let failed = || match blames_nobody {
            true => Stop::Unknown,
            false => Stop::Unsafe,
        };
        for (number, Question { check, wish }) in (1..).zip(plan.questions(app)) {
            let run = self.parts.checks.run(check, wish.as_ref(), world.of(app));
            let run = run.await.map_err(|error| match error {
                CheckError::NotTyped { .. } => failed(),
                CheckError::BadCheck { .. } => Stop::Unknown,
                CheckError::Visit(error) => Stop::Failed(error),
            })?;
            match says(run, check, number) {
                Says::Passed => {}
                Says::Failed(_) => return Err(failed()),
                Says::Silent(_) | Says::Unsure { .. } => return Err(Stop::Unknown),
            }
        }
        Ok(())
    }

    /// What everybody of the checks sees in this app.
    async fn look(
        &self,
        plan: &Plan<'_>,
        world: &Both,
        app: App,
        texts: &BTreeSet<String>,
    ) -> Result<Shown, Stop> {
        let machine: &MachineId = &world.of(app).app;
        let (observations, clock) = (&*self.parts.observations, &*self.parts.clock);
        let mut shown = Shown::default();
        for person in &plan.people {
            let look = look_around(observations, clock, machine, person).await;
            let look = look.map_err(Stop::Failed)?;
            let mut pages = look.pages.iter();
            // Its people would open it, too. The new app has passed its own tests before.
            if app == App::Old && pages.any(|page| matches!(page.shows, Shows::NotShown)) {
                return Err(Stop::Unsafe);
            }
            if !look.saw_all {
                return Err(Stop::Unknown);
            }
            shown.add(person, &look, texts);
        }
        Ok(shown)
    }
}

fn build_of(row: &VersionRecord) -> Result<&Build, Stop> {
    let missing = || ours("a version of this test has no build");
    row.build.as_ref().ok_or_else(missing)
}

fn question(row: &VersionRecord, build: &Build) -> Question {
    Question {
        check: build.check.clone(),
        wish: Some(row.family.clone()),
    }
}
