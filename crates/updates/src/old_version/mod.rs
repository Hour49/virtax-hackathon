//! Does an old version still work with the new data, beside the new app (spec 05, "Is the old version
//! still safe?")?

mod side_by_side;
mod texts;

use crate::copy::{Copier, WorldFailed};
use crate::crawl::{Seen, Shows, can_be_our_silence, look_around, page_of};
use crate::run::asking::{Question, Says, in_time, says};
use crate::run::new_app::owner_checks;
use crate::run::worlds::people_of;
use futures_util::{StreamExt, TryStreamExt, stream};
use side_by_side::{Before, Left};
use std::collections::BTreeSet;
use std::sync::Arc;
use texts::{Shown, typed};
use yours_core::Answer;
use yours_core::ids::{FamilyId, MachineId, OperationId, PersonId, PointId, UpdateId, VersionId};
use yours_core::ports::fleet::{Fleet, FleetError, SecondApp, SecondMachine, TestWorld};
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

/// So many people look around in one app at the same time. It is one machine with 256 MiB, and PHP lets a page of
/// the class app take 64 MiB. Two such pages leave half of the machine free. Four fill it, so a version whose
/// pages take much could break only because of this test (spec 05).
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
                Err(Stop::Unsafe(why)) => {
                    let version = &old.id;
                    tracing::info!(%version, why, "an old version is not safe with the new data");
                    Ok(Some(OldVersionSafety::Unsafe))
                }
                Err(Stop::Unknown) => Ok(None),
                Err(Stop::Failed(error)) => Err(error.into()),
            }
        })
    }
}

/// Why the test ends before its end.
enum Stop {
    /// Why, for the log. It has no text of a page or of a check.
    Unsafe(String),
    /// Nobody knows whose fault it is.
    Unknown,
    /// Passed on as it is. The run knows what a machine that is gone means.
    Failed(VisitError),
}

fn not_safe(why: impl Into<String>) -> Stop {
    Stop::Unsafe(why.into())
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
    /// All worlds of both halves. The checks of the old version in one turn may share a world. Each wish was
    /// written and tested alone, so it may hide what the next check looks for. Those of the owner are written to
    /// go together.
    fn turns(&self) -> Vec<Turn<'_>> {
        let halves = [App::Old, App::New].into_iter();
        let turns = halves.flat_map(|first| {
            let wishes = self.of_wishes.chunks(1);
            let checks = wishes.chain([self.of_old_owner.as_slice()]);
            checks.map(move |of_old| Turn { first, of_old })
        });
        turns.collect()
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
        self.all_worlds(&plan).await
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
            Err(ReleaseError::Missing) => return Err(not_safe("its release is gone")),
            Err(error @ (ReleaseError::Damaged { .. } | ReleaseError::Failed { .. })) => {
                return Err(ours(error));
            }
        };
        let contract = its_release.contract;
        if release.contract != contract && !release.keeps.contains(&contract) {
            return Err(not_safe("the new release does not keep its data contract"));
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

    /// With the new data and the new release, and the gate is open.
    async fn world(&self, plan: &Plan<'_>) -> Result<Both, (Stop, Left)> {
        let serves = Serves::Everyone {
            release: plan.release.id.clone(),
        };
        let (app, beside) = (&plan.new_app, plan.old_app.clone());
        let copier = &self.parts.copier;
        let made = copier.world_beside(plan.update, app, &serves, beside);
        let world = match made.await {
            Ok(world) => world,
            Err(error) => return Err(not_made(&error)),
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
                let (ended, left) = self.removed(&world.id, Err(stop)).await;
                Err((ended.err().unwrap_or(Stop::Unknown), left))
            }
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

    /// The others are copies of the same data as the first world, so they need no look of their own at what stood
    /// there before. If the first world comes to no answer, theirs does not count, and nobody waits for ever.
    async fn turn(
        &self,
        plan: &Plan<'_>,
        world: &Both,
        Turn { first, of_old }: Turn<'_>,
        before: &Before,
        is_first: bool,
    ) -> Result<(), Stop> {
        let (second, of_first, of_second) = match first {
            App::Old => (App::New, of_old, plan.of_new.as_slice()),
            App::New => (App::Old, plan.of_new.as_slice(), of_old),
        };
        if is_first {
            before.tell(self.shown_before(plan, world).await?);
        }
        // It passed these before, and nobody has done anything here yet.
        let blames_nobody = first == App::New;
        self.ask(world, first, of_first, blames_nobody).await?;

        let mut texts = typed(of_first, &plan.of_wishes);
        let before = before.known().await;
        texts.retain(|text| !before.contains(text));
        let [by_first, by_second] = self
            .look_in_both(plan, world, [first, second], &texts)
            .await?;
        // The main app does not know what a wish saves, so the texts of a wish can't prove anything.
        let has_to_prove = of_first.iter().all(|one| one.wish.is_none());
        let proves_nothing = has_to_prove && by_first.to_anybody().next().is_none();
        if by_first != by_second {
            let why = format!("not everything that the {first:?} app saved is in both apps");
            return Err(not_safe(why));
        }
        if proves_nothing {
            return Err(not_safe(format!(
                "no app shows what the {first:?} app saved"
            )));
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
        let failed = |wish: Option<&FamilyId>, why: &str| match blames_nobody {
            true => Stop::Unknown,
            false => {
                let whose = if wish.is_some() { "wish" } else { "owner" };
                not_safe(format!("the {whose}'s checks in the {app:?} app: {why}"))
            }
        };
        for (number, Question { check, wish }) in (1..).zip(questions) {
            let run = self.parts.checks.run(check, wish.as_ref(), world.of(app));
            // On a slow server, or in an app that takes its time: nobody knows how it would have ended.
            let run = in_time(&*self.parts.clock, run).await;
            let run = run.ok_or(Stop::Unknown)?.map_err(|error| match error {
                CheckError::NotTyped { .. } => {
                    failed(wish.as_ref(), "a field is something else there")
                }
                CheckError::BadCheck { .. } => Stop::Unknown,
                CheckError::NotBegun(error) => Stop::Failed(error.into()),
                CheckError::Visit(error) => Stop::Failed(error),
            })?;
            match says(run, check, number) {
                Says::Passed => {}
                // Without the list, it names no page.
                Says::Failed(at) => return Err(failed(wish.as_ref(), &at.told(&[]))),
                Says::Silent(_) | Says::TooSlow | Says::NoCheck { .. } | Says::Unsure { .. } => {
                    return Err(Stop::Unknown);
                }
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
        let endless = &plan.release.endless_pages;
        let looks = plan.people.iter().map(|person| async move {
            let look = look_around(observations, clock, machine, person, endless).await;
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
            let breaks = |page: &Seen| match page.shows {
                Shows::NotShown => true,
                // We turn an endless page only once, so an error there says that the others are broken, too.
                Shows::Page { status, .. } => {
                    status >= 500
                        && !can_be_our_silence(status)
                        && endless.contains(page_of(&page.address))
                }
                Shows::TooMuch => false,
            };
            if app == App::Old && pages.any(breaks) {
                return Err(not_safe("a page is broken, or nobody would see it"));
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
        // Its app is still the one of its own release.
        check: build.check.to_run().clone(),
        wish: Some(row.family.clone()),
    }
}

/// After this, nobody can name what the fleet may have made.
fn not_made(error: &WorldFailed) -> (Stop, Left) {
    match error {
        WorldFailed::NotACopy => (ours(error), Left::LiveDatabase),
        WorldFailed::Fleet(FleetError::CannotStart { .. } | FleetError::StillStarting) => {
            (Stop::Unknown, Left::Something)
        }
        WorldFailed::Fleet(
            FleetError::Full
            | FleetError::NotBuilt
            | FleetError::OtherBase
            | FleetError::Platform(_)
            | FleetError::Ledger(_),
        )
        | WorldFailed::NoPoint
        | WorldFailed::NotPaused
        | WorldFailed::Points(_)
        | WorldFailed::Store(_)
        | WorldFailed::Ledger(_) => (ours(error), Left::Something),
    }
}
