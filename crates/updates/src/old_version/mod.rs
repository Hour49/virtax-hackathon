//! Does an old version still work with the new data, beside the new app (spec 05, "Is the old version
//! still safe?")?

mod texts;

use crate::copy::{Copier, WorldFailed};
use crate::crawl::{Shows, look_around};
use crate::run::asking::{Question, Says, says};
use crate::run::new_app::owner_checks;
use crate::run::worlds::people_of;
use futures_util::{StreamExt, TryStreamExt, stream};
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

/// So many people look around in one app at the same time, and it is one machine with 256 MiB. A page of the class
/// app may take 64 MiB. Two of them leave half of the machine for its system and its web server, and with four a
/// version whose pages take much could break only because of this test.
const AT_ONCE: usize = 2;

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

/// What is the same in every world of the test.
struct Plan<'a> {
    update: &'a UpdateId,
    release: &'a NewRelease,
    new_app: PointId,
    old_app: SecondApp,
    /// Its own check, and those of the versions that it is built on.
    of_wishes: Vec<Question>,
    /// Of its own release.
    of_old_owner: Vec<Question>,
    of_new: Vec<Question>,
    people: Vec<PersonId>,
}

impl Plan<'_> {
    /// The checks of the old version that may share a world. Each wish was written and tested alone, so it
    /// may hide what the next check looks for. Those of the owner are written to go together.
    fn turns(&self) -> impl Iterator<Item = &[Question]> {
        let wishes = self.of_wishes.chunks(1);
        wishes.chain([self.of_old_owner.as_slice()])
    }
}

/// One world of a half.
#[derive(Clone, Copy)]
struct Turn<'a> {
    /// The app that saves first.
    first: App,
    of_old: &'a [Question],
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
        let mut before = None;
        for first in [App::Old, App::New] {
            for of_old in plan.turns() {
                let turn = Turn { first, of_old };
                let world = self.world(&plan).await?;
                let ended = self.turn(&plan, &world, turn, &mut before).await;
                // Without this there is no answer. The end of the update finds the world.
                let dropped = self.parts.copier.drop_world(&world.new.id).await;
                dropped.map_err(ours)?;
                ended?;
            }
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

        let mut of_wishes = vec![question(old, build)];
        let mut above = &old.parent;
        let mut row;
        while let AppVersion::Wish(id) = above {
            row = self.row(id).await?;
            of_wishes.push(question(&row, build_of(&row)?));
            above = &row.parent;
        }
        let of_old_owner = owner_checks(&its_release);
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
            people: people_of(
                [&of_wishes, &of_old_owner, &of_new]
                    .into_iter()
                    .flatten()
                    .map(|one| &one.check),
            ),
            of_wishes,
            of_old_owner,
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

    /// `before` is filled in the first world. The others are copies of the same data.
    async fn turn(
        &self,
        plan: &Plan<'_>,
        world: &Both,
        Turn { first, of_old }: Turn<'_>,
        before: &mut Option<BTreeSet<String>>,
    ) -> Result<(), Stop> {
        let (second, of_first, of_second) = match first {
            App::Old => (App::New, of_old, plan.of_new.as_slice()),
            App::New => (App::Old, plan.of_new.as_slice(), of_old),
        };
        let before = match before {
            Some(before) => before,
            None => before.insert(self.shown_before(plan, world).await?),
        };
        // It passed these before, and nobody has done anything here yet.
        let blames_nobody = first == App::New;
        self.ask(world, first, of_first, blames_nobody).await?;

        let mut texts = typed(of_first, &plan.of_wishes);
        texts.retain(|text| !before.contains(text));
        let [by_first, by_second] = self
            .look_in_both(plan, world, [first, second], &texts)
            .await?;
        // The main app does not know what a wish saves, so the texts of a wish can't prove anything.
        let has_to_prove = of_first.iter().all(|one| one.wish.is_none());
        let proves_nothing = has_to_prove && by_first.to_anybody().next().is_none();
        if by_first != by_second || proves_nothing {
            return Err(Stop::Unsafe);
        }
        self.ask(world, second, of_second, false).await
    }

    /// The texts of the owner's checks that an app shows although nobody has typed anything.
    async fn shown_before(&self, plan: &Plan<'_>, world: &Both) -> Result<BTreeSet<String>, Stop> {
        let mut all = typed(&plan.of_old_owner, &plan.of_wishes);
        all.extend(typed(&plan.of_new, &plan.of_wishes));
        let mut before = BTreeSet::new();
        let both = [App::Old, App::New];
        for shown in self.look_in_both(plan, world, both, &all).await? {
            before.extend(shown.to_anybody().cloned());
        }
        Ok(before)
    }

    /// All of these checks, until one does not pass.
    async fn ask(
        &self,
        world: &Both,
        app: App,
        questions: &[Question],
        blames_nobody: bool,
    ) -> Result<(), Stop> {
        let failed = || match blames_nobody {
            true => Stop::Unknown,
            false => Stop::Unsafe,
        };
        for (number, Question { check, wish }) in (1..).zip(questions) {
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

    /// Both at the same time: each app has a machine of its own, and looking changes nothing. What goes wrong in
    /// the first one counts, also if the second one was faster.
    async fn look_in_both(
        &self,
        plan: &Plan<'_>,
        world: &Both,
        [first, second]: [App; 2],
        texts: &BTreeSet<String>,
    ) -> Result<[Shown; 2], Stop> {
        let looks = [first, second].map(|app| self.look(plan, world, app, texts));
        let looks: Vec<_> = stream::iter(looks).buffered(2).try_collect().await?;
        looks.try_into().map_err(|_| ours("a look is missing"))
    }

    /// What everybody of the checks sees in this app. A few of them look at the same time, and what they saw is
    /// read in the order of the people. So the answer is the one that they would give one after the other.
    async fn look(
        &self,
        plan: &Plan<'_>,
        world: &Both,
        app: App,
        texts: &BTreeSet<String>,
    ) -> Result<Shown, Stop> {
        let machine: &MachineId = &world.of(app).app;
        let (observations, clock) = (&*self.parts.observations, &*self.parts.clock);
        let looks = plan.people.iter().map(|person| async move {
            let look = look_around(observations, clock, machine, person).await;
            (person, look)
        });
        // Nothing of it runs before it is its turn.
        let looks: Vec<_> = looks.collect();
        let mut looks = stream::iter(looks).buffered(AT_ONCE);
        let mut shown = Shown::default();
        while let Some((person, look)) = looks.next().await {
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
