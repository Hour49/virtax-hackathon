//! A school whose app gets a new release, and one old version of the app: `steps`, built on `words`.
//!
//! **What an app shows is a small model.** A check that passes saves the texts that it types. Both apps show
//! every saved text to everybody, unless the test says otherwise. So the test of an old version has to find
//! out what the plan of a test did. Each time that it looks into a world, the stage makes sure that the
//! world is right.

use crate::held_fleet::{Call, HeldFleet};
use crate::outside::{FakeSchools, NoLimit, Seam, SlowChecks, until_it_ends};
use crate::turnstile::{Turnstile, with_help};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::check::{Check, FailureReason};
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{FamilyId, Hash, MachineId, PersonId, PointId, TestWorldId, UpdateId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::Runner;
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, NewBuild, Retire, TestWorld};
use yours_core::ports::guest::PageRequest;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, Gate, LiveStore, StoreError};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::updates::{NewRelease, OldWithNew};
use yours_core::ports::versions::{
    CheckError, CheckRun, Checks, Observation, Observations, VisitError,
};
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{OldVersionSafety, VersionRecord};
use yours_testkit::answers::{Asked, FakeApp, FakeChecks, check_run, html};
use yours_testkit::build::{
    built, family, file, main_app, operation, person, release, renamed, school_time, update,
    version, wish,
};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, SIZE, private};
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::{FakePlatform, Server};
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::FakeReleases;
use yours_updates::copy::{self, Copier, Taken};
use yours_updates::old_version::{Mixed, Parts};
use yours_updates::pause::OnePause;

const OLD: &str = "release-1";
const NEW: &str = "release-2";
pub const TEACHER: &str = "teacher-1";
pub const OLD_TEXT: &str = "The old app wrote this";
pub const NEW_TEXT: &str = "The new app wrote this";
/// Whoever does something in one of the checks.
pub const ALL_PEOPLE: [&str; 4] = ["pupil-6", "pupil-5", TEACHER, "teacher-2"];
/// The checks that belong to the old version. The name of a check is the page that it opens first.
pub const OLD_CHECKS: [&str; 3] = ["/own", "/parent", "/owner-old"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum App {
    Old,
    New,
}

impl App {
    pub fn other(self) -> Self {
        match self {
            Self::Old => Self::New,
            Self::New => Self::Old,
        }
    }
}

/// How a check ends that does not pass.
#[derive(Debug, Clone)]
pub enum Ends {
    Fails(FailureReason),
    /// It says nothing about its last step.
    CutOff,
    Error(CheckError),
}

/// This app does not show this saved text. `from`: to one person only.
#[derive(Debug, Clone, Copy)]
pub struct Hides {
    pub viewer: App,
    pub text: &'static str,
    pub from: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct OwnerCheck {
    pub who: &'static str,
    /// Empty: it only opens a page.
    pub types: &'static str,
    pub also_types: &'static str,
}

/// The machines of one world: the database and both apps.
pub const OF_A_WORLD: u64 = 3;
/// Both halves of the test of `steps`.
pub const ALL_WORLDS: usize = 2 * OLD_CHECKS.len();

/// What happens in one test. The halves count from 0.
pub struct Plan {
    /// So many machines have room beside the live database. All worlds of a test, if nobody says otherwise.
    pub room: u64,
    /// What `ends` and `page` say happens only while another world is there.
    pub only_beside_others: bool,
    pub owner_old: OwnerCheck,
    pub owner_new: OwnerCheck,
    pub keeps: Vec<u64>,
    pub new_contract: u64,
    pub old_release_is_there: bool,
    pub ends: Vec<(usize, &'static str, Ends)>,
    pub hides: Vec<Hides>,
    /// It shows only what was saved through itself.
    pub sees_only_its_own: Option<App>,
    /// What an app shows to everybody, also before anything was saved.
    pub always: Vec<(App, &'static str)>,
    /// After this check of the old version, its other checks fail in the same world: it has put away the
    /// message that they look for.
    pub hides_for_others: Option<&'static str>,
    /// One more page of an app in one half.
    pub page: Option<(usize, App, Result<Observation, VisitError>)>,
    /// What this person gets there instead, in every world.
    pub page_for: Vec<(App, &'static str, VisitError)>,
    /// Every page `/` has a link to a calendar without an end. In this app, every month but the first is this answer.
    pub calendar: Option<(App, Option<Result<Observation, VisitError>>)>,
    pub endless_pages: Vec<&'static str>,
    /// Its own check opens so many pages, each of them slowly.
    pub slow_own_check: Option<u64>,
}

impl Default for Plan {
    fn default() -> Self {
        let check = |who, types| OwnerCheck {
            who,
            types,
            also_types: "",
        };
        Self {
            room: 100,
            only_beside_others: false,
            owner_old: check(TEACHER, OLD_TEXT),
            owner_new: check("teacher-2", NEW_TEXT),
            keeps: vec![1],
            new_contract: 2,
            old_release_is_there: true,
            ends: vec![],
            hides: vec![],
            sees_only_its_own: None,
            always: vec![],
            hides_for_others: None,
            page: None,
            page_for: vec![],
            calendar: None,
            endless_pages: vec![],
            slow_own_check: None,
        }
    }
}

/// One thing that the test of the old version did.
#[derive(Debug, Clone)]
pub struct Did {
    pub world: TestWorldId,
    pub app: App,
    pub what: What,
    /// How many worlds were there at this moment.
    pub worlds: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Check {
        name: &'static str,
    },
    /// Somebody saw the page with everything that was saved.
    Look {
        who: &'static str,
    },
}

struct Saved {
    text: String,
    by: App,
    /// Of a wish. The main app does not know it.
    of_a_wish: bool,
}

/// All that happened in the test worlds.
#[derive(Default)]
struct Happened {
    saved: BTreeMap<TestWorldId, Vec<Saved>>,
    did: Vec<Did>,
    /// Every check that ran, and whose it is. `None`: an owner's.
    asked: Vec<(Option<FamilyId>, Check)>,
}

impl Happened {
    /// The app whose check comes first says which half it is. Before any check, it is the first one: there,
    /// somebody looks at what both apps show before anything is typed.
    fn half_of(&self, world: &TestWorldId) -> usize {
        let mut its = self.did.iter().filter(|did| did.world == *world);
        let first = its.find(|did| matches!(did.what, What::Check { .. }));
        usize::from(first.is_some_and(|did| did.app == App::New))
    }
}

/// Looks into a world the way the checks and the pages see it.
struct Eyes {
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    plan: Plan,
    happened: Mutex<Happened>,
}

fn check_of(name: &str, who: &str, texts: &[&str]) -> Check {
    let mut steps = vec![serde_json::json!({ "open": name })];
    for text in texts.iter().filter(|text| !text.is_empty()) {
        let field = serde_json::json!({ "label": "Message", "value": text });
        let form = serde_json::json!({ "heading": "New message" });
        steps.push(serde_json::json!({ "submit": { "form": form, "fields": [field] } }));
    }
    steps.push(serde_json::json!({ "expect_status": 200 }));
    let check = serde_json::json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": who, "steps": steps }],
    });
    serde_json::from_value(check).unwrap()
}

fn owners(name: &str, check: OwnerCheck) -> Check {
    check_of(name, check.who, &[check.types, check.also_types])
}

fn as_shown(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The machines of test worlds that are there now.
fn machines(ledger: &FakeLedger) -> Vec<MachineRecord> {
    let mut rows = run(ledger.open_again().machines()).unwrap();
    rows.retain(|row| row.state != MachineState::Gone && row.world != World::Live);
    rows
}

fn count_worlds(ledger: &FakeLedger) -> usize {
    let worlds = machines(ledger).into_iter().map(|row| row.world);
    worlds.collect::<BTreeSet<_>>().len()
}

fn migrations() -> Vec<Migration> {
    let id = "an-invented-change";
    let sha256 = Hash::of(id.as_bytes());
    let change = serde_json::json!({ "id": id, "path": "migrations/001.sql", "sha256": sha256 });
    vec![serde_json::from_value(change).unwrap()]
}

impl Eyes {
    /// The world is as it has to be. Which one it is, which app this machine runs, and how many worlds are
    /// there.
    fn look(&self, machine: &MachineId, who: &PersonId) -> (TestWorldId, App, usize) {
        // Not through the port: a failure that is planned for the test itself is not ours.
        let rows = run(self.ledger.open_again().machines()).unwrap();
        let its = rows.iter().find(|row| row.id == *machine).unwrap();
        let there = rows
            .iter()
            .filter(|row| row.state != MachineState::Gone && row.world != World::Live);
        let there: Vec<_> = there.collect();
        let machines = there.iter().filter(|row| row.world == its.world);
        assert_eq!(
            machines.count() as u64,
            OF_A_WORLD,
            "two apps and a database"
        );
        let worlds: BTreeSet<_> = there.iter().map(|row| &row.world).collect();
        let World::Test(id) = &its.world else {
            panic!("it is of the live system")
        };
        let app = match &its.purpose {
            Purpose::App(Serves::Everyone { release: of }) if *of == release(NEW) => App::New,
            Purpose::App(Serves::Shared { version: of }) if *of == version("steps") => App::Old,
            other @ (Purpose::App(_) | Purpose::Database | Purpose::Workspace { .. }) => {
                panic!("nobody tests {other:?}")
            }
        };
        let point = self.live.point(&its.world).unwrap();
        assert_eq!((point.release(), point.gate()), (&release(NEW), Gate::Open));
        let changes: Vec<_> = migrations().into_iter().map(|one| one.id).collect();
        assert_eq!(self.live.migrations(&its.world), Ok(changes));
        let access = run(self.live.access(&its.world, who)).unwrap().unwrap();
        assert_eq!(*access.version(), wish("steps"), "{who} uses it");

        (id.clone(), app, worlds.len())
    }

    fn check(
        &self,
        check: &Check,
        wish: Option<&FamilyId>,
        world: &TestWorld,
    ) -> Result<CheckRun, CheckError> {
        let value = serde_json::to_value(check).unwrap();
        let scene = &value["scenes"][0];
        let who = &check.scenes.as_slice()[0].person;
        let (world, app, worlds) = self.look(&world.app, who);
        let opens = scene["steps"][0]["open"].as_str().unwrap();
        let all = OLD_CHECKS.into_iter().chain(["/owner-new"]);
        let name = all.into_iter().find(|name| *name == opens).unwrap();
        let (on, of) = match name {
            "/own" => (App::Old, Some(family("steps"))),
            "/parent" => (App::Old, Some(family("words"))),
            "/owner-old" => (App::Old, None),
            _ => (App::New, None),
        };
        assert_eq!((app, wish), (on, of.as_ref()), "{name}");

        let mut happened = self.happened.lock().unwrap();
        happened.asked.push((wish.cloned(), check.clone()));
        let hides = self.plan.hides_for_others.filter(|hides| *hides != name);
        let is_hidden = happened.did.iter().any(|did| {
            let after = |hides| did.what == What::Check { name: hides };
            app == App::Old && did.world == world && hides.is_some_and(after)
        });
        happened.did.push(Did {
            world: world.clone(),
            app,
            what: What::Check { name },
            worlds,
        });
        if is_hidden {
            let failed = [(1, 1, FailureReason::ExpectationFailed)];
            return Ok(check_run(check, &failed).unwrap());
        }
        let half = happened.half_of(&world);
        let happens = worlds > 1 || !self.plan.only_beside_others;
        let mut planned = self.plan.ends.iter().filter(|_| happens);
        match planned.find(|(h, n, _)| (*h, *n) == (half, name)) {
            Some((_, _, Ends::Error(error))) => return Err(error.clone()),
            Some((_, _, Ends::Fails(reason))) => {
                return Ok(check_run(check, &[(1, 1, *reason)]).unwrap());
            }
            Some((_, _, Ends::CutOff)) => {
                let mut run = check_run(check, &[]).unwrap();
                run.steps.pop();
                return Ok(run);
            }
            None => {}
        }
        for step in scene["steps"].as_array().unwrap() {
            let Some(text) = step["submit"]["fields"][0]["value"].as_str() else {
                continue;
            };
            let saved = Saved {
                text: as_shown(text),
                by: app,
                of_a_wish: wish.is_some(),
            };
            happened.saved.entry(world.clone()).or_default().push(saved);
        }
        Ok(check_run(check, &[]).unwrap())
    }

    fn page(&self, asked: &Asked) -> Result<Observation, VisitError> {
        let (world, app, worlds) = self.look(&asked.machine, &asked.person);
        let half = self.happened.lock().unwrap().half_of(&world);
        let happens = worlds > 1 || !self.plan.only_beside_others;
        let its = (app, asked.person.as_str());
        let mut for_one = self.plan.page_for.iter();
        let for_one = for_one.find(|(app, who, _)| (*app, *who) == its);
        match asked.request.path.as_str() {
            "/" => {
                let mut links = "<a href=\"/saved\">All</a> <a href=\"/more\">More</a>".to_owned();
                if self.plan.calendar.is_some() {
                    links += " <a href=\"/calendar\">Calendar</a>";
                }
                Ok(html(200, &links))
            }
            path if path.starts_with("/calendar") => {
                let month = path
                    .split_once('=')
                    .map_or(0, |(_, month)| month.parse().unwrap());
                let (of, breaks) = self.plan.calendar.as_ref().unwrap();
                match breaks {
                    Some(answer) if *of == app && month > 0 => answer.clone(),
                    Some(_) | None => {
                        let next: u32 = month + 1;
                        Ok(html(
                            200,
                            &format!("<a href=\"/calendar?month={next}\">Later</a>"),
                        ))
                    }
                }
            }
            "/saved" => {
                let who = ALL_PEOPLE.into_iter().find(|who| *who == its.1).unwrap();
                let what = What::Look { who };
                let did = Did {
                    world,
                    app,
                    what,
                    worlds,
                };
                Ok(html(200, &self.saved(did, who)))
            }
            "/more" if for_one.is_some() => Err(for_one.unwrap().2.clone()),
            "/more" => match &self.plan.page {
                Some((h, a, page)) if happens && (*h, *a) == (half, app) => page.clone(),
                Some(_) | None => Ok(html(200, "Nothing more")),
            },
            other => panic!("nobody links to {other}"),
        }
    }

    /// Everything that this person sees in this app.
    fn saved(&self, did: Did, person: &str) -> String {
        let (world, app) = (did.world.clone(), did.app);
        let mut happened = self.happened.lock().unwrap();
        happened.did.push(did);
        let hidden = |text: &str| {
            self.plan.hides.iter().any(|hides| {
                hides.viewer == app
                    && as_shown(hides.text) == text
                    && hides.from.is_none_or(|from| from == person)
            })
        };
        let is_seen = |one: &&Saved| {
            let its_own = app == one.by || self.plan.sees_only_its_own != Some(app);
            its_own && !hidden(&one.text) && (app == App::Old || !one.of_a_wish)
        };
        let saved = happened.saved.get(&world).map_or(&[][..], Vec::as_slice);
        let saved = saved.iter().filter(is_seen).map(|one| one.text.as_str());
        let always = self.plan.always.iter().filter(|(shows, _)| *shows == app);
        let texts = saved.chain(always.map(|(_, text)| *text));
        texts.map(|text| format!("<p>{text}</p>\n")).collect()
    }
}

fn seam<T: ?Sized>(places: &Arc<Places>, inner: Arc<T>) -> Arc<Seam<T>> {
    let places = places.clone();
    Arc::new(Seam { inner, places })
}

/// Before every check and every visit.
struct Held<T: ?Sized> {
    inner: Arc<T>,
    turnstile: Option<Arc<Turnstile<Waits>>>,
}

/// Who waits, and at which machine.
#[derive(Debug, Clone)]
pub struct Waits {
    pub machine: MachineId,
    pub person: PersonId,
    pub is_check: bool,
}

impl<T: ?Sized> Held<T> {
    async fn pass(&self, machine: &MachineId, person: &PersonId, is_check: bool) {
        if let Some(turnstile) = &self.turnstile {
            let (machine, person) = (machine.clone(), person.clone());
            let what = Waits {
                machine,
                person,
                is_check,
            };
            turnstile.pass(what).await;
        }
    }
}

impl Checks for Held<dyn Checks> {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            let who = &check.scenes.as_slice()[0].person;
            self.pass(&world.app, who, true).await;
            self.inner.run(check, wish, world).await
        })
    }
}

impl Observations for Held<dyn Observations> {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async move {
            self.pass(machine, person, false).await;
            self.inner.visit(machine, person, request).await
        })
    }

    fn record<'a>(
        &'a self,
        world: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<serde_json::Value>, StoreError> {
        self.inner.record(world, person, record)
    }
}

pub struct Stage {
    platform: Arc<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub fleet: Arc<FakeFleet>,
    database: Arc<FakeDatabase>,
    pub releases: Arc<FakeReleases>,
    clock: Arc<FakeClock>,
    pub opened: Arc<Mutex<Vec<u64>>>,
    ids: Arc<FakeIds>,
    eyes: Arc<Eyes>,
    new: NewRelease,
    calls: Mutex<Vec<String>>,
    /// With this, a world counts as taken room only when it is ready, and it waits here before that.
    pub slow_worlds: Option<Arc<Turnstile<()>>>,
}

fn the_update() -> UpdateId {
    update("update-1")
}

fn app_of(letter: &str) -> AppSource {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    AppSource::Image { reference }
}

fn release_of(id: &str, letter: &str, contract: u64, check: Check) -> NewRelease {
    NewRelease {
        id: release(id),
        previous: (id == NEW).then(|| release(OLD)),
        app: app_of(letter),
        migrations: migrations(),
        owner_checks: vec![check],
        contract: contract.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![],
        endless_pages: [].into(),
    }
}

fn new_release(plan: &Plan, check: Check) -> NewRelease {
    let keeps = plan.keeps.iter().map(|number| (*number).try_into());
    let endless = plan.endless_pages.iter();
    NewRelease {
        keeps: keeps.map(Result::unwrap).collect(),
        endless_pages: endless.map(ToString::to_string).collect(),
        ..release_of(NEW, "b", plan.new_contract, check)
    }
}

impl Stage {
    pub fn new(change: impl FnOnce(&mut Plan)) -> Self {
        let mut plan = Plan::default();
        change(&mut plan);
        run(Self::build(plan))
    }

    async fn build(plan: Plan) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = Arc::new(FakeLive::new(School::invented(), release(OLD)));
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let database = Arc::new(database.unwrap());
        let clock = Arc::new(FakeClock::new(school_time()));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone())
            .with_live(live.clone())
            .with_database(database.clone());

        let old = release_of(OLD, "a", 1, owners("/owner-old", plan.owner_old));
        let check = owners("/owner-new", plan.owner_new);
        let new = new_release(&plan, check);
        let releases = FakeReleases::default();
        for one in [&old, &new] {
            let (app, inside) = (Arc::new(PlainApp), Inside::default());
            fleet.add_app(&one.app, app, inside).unwrap();
            let school = fleet.capture_school(&one.id).await.unwrap();
            let base = fleet.build_base(&one.id, &one.app, &school).await;
            base.unwrap();
            if one.id != old.id || plan.old_release_is_there {
                releases.add(one.clone());
            }
        }
        let eyes = Eyes {
            ledger: ledger.clone(),
            live: live.clone(),
            plan,
            happened: Mutex::default(),
        };
        let stage = Self {
            platform,
            ledger,
            live,
            fleet: Arc::new(fleet),
            database,
            releases: Arc::new(releases),
            clock,
            opened: Arc::default(),
            ids: Arc::default(),
            eyes: Arc::new(eyes),
            new,
            calls: Mutex::default(),
            slow_worlds: None,
        };
        stage.add_versions().await;
        // As the update does it before anything is tested.
        let copier = stage.copier(&Arc::default());
        let taken = copier.take(&the_update(), &operation("copy-1")).await;
        assert!(matches!(taken, Ok(Taken::Point(_))), "{taken:?}");
        let machines = stage.eyes.plan.room + 1;
        let system_bytes = 512 << 20;
        stage.platform.set_server(Server {
            total_bytes: system_bytes + machines * SIZE.memory_bytes,
            system_bytes,
            ..Server::default()
        });
        stage
    }

    async fn add_versions(&self) {
        let base = self.ledger.base(&release(OLD)).await.unwrap().unwrap();
        let words = ("words", AppVersion::Main, "/parent", "pupil-5");
        let steps = ("steps", wish("words"), "/own", "pupil-6");
        let mut parent: PointId = base.point;
        for (name, on, check, who) in [words, steps] {
            let new = NewBuild {
                version: version(name),
                parent: parent.clone(),
                files: vec![file(&format!("pages/{name}.php"), name)],
            };
            let mut record = built(name);
            record.parent = on;
            let build = record.build.as_mut().unwrap();
            build.check = check_of(check, who, &["A text of a wish"]).into();
            build.clean_point = self.fleet.publish(&new).await.unwrap();
            parent = build.clean_point.clone();
            self.ledger.save_version(&record).await.unwrap();
        }
    }

    fn copier(&self, places: &Arc<Places>) -> Copier {
        let connections = FakeConnections::new(self.platform.clone(), self.live.clone());
        connections.starts_with(World::Live, run(self.database.machine()).unwrap());
        let ledger = seam(places, self.ledger.clone());
        let log: Arc<dyn OperationLog> = ledger.clone();
        let database = seam(places, self.database.clone());
        let schools = FakeSchools(self.platform.clone(), self.database.clone());
        Copier::new(copy::Parts {
            runner: Arc::new(Runner::new(log, places.clone())),
            ledger,
            release: seam(places, self.live.clone()),
            pages: Arc::new(FakeGate::default()),
            points: database.clone(),
            database,
            fleet: self.fleet_of_worlds(places),
            connections: seam(places, Arc::new(connections)),
            schools: seam(places, Arc::new(schools)),
            limit: Arc::new(NoLimit),
            one_pause: OnePause::default(),
        })
    }

    fn fleet_of_worlds(&self, places: &Arc<Places>) -> Arc<dyn Fleet> {
        let fleet = seam(places, self.fleet.clone());
        match &self.slow_worlds {
            None => fleet,
            Some(turnstile) => Arc::new(HeldFleet {
                inner: fleet,
                turnstile: turnstile.clone(),
                waits: |call| matches!(call, Call::CopyWorld).then_some(()),
                removed: Box::new(|_| {}),
            }),
        }
    }

    /// The next world is ready, if one is being made.
    fn makes_a_world(&self) -> bool {
        let slow = self.slow_worlds.as_ref();
        let slow = slow.filter(|slow| !slow.waiting().is_empty());
        slow.inspect(|slow| slow.call(0)).is_some()
    }

    /// One test of the old version. `None`: the program ended in it.
    pub fn test(&self, places: Places) -> Option<Result<Option<OldVersionSafety>, CheckError>> {
        let places = Arc::new(places);
        let mixed = self.mixed(&places, None);
        let old = self.old();
        let ended = until_it_ends(mixed.test(&the_update(), &old, &self.new));
        *self.calls.lock().unwrap() = places.calls();
        ended
    }

    /// The same, and every check and every visit waits at a turnstile. `next` is asked each time that nothing
    /// goes on without it: which of these goes on?
    pub fn test_held(
        &self,
        places: Places,
        mut next: impl FnMut(&[Waits]) -> usize,
    ) -> Option<Result<Option<OldVersionSafety>, CheckError>> {
        let places = Arc::new(places);
        let turnstile = Arc::new(Turnstile::default());
        let mixed = self.mixed(&places, Some(&turnstile));
        let old = self.old();
        let ended = with_help(mixed.test(&the_update(), &old, &self.new), || {
            let waiting = turnstile.waiting();
            if waiting.is_empty() {
                return self.makes_a_world();
            }
            turnstile.call(next(&waiting));
            true
        });
        *self.calls.lock().unwrap() = places.calls();
        ended
    }

    /// The test world of this machine.
    pub fn world_of(&self, machine: &MachineId) -> TestWorldId {
        let row = run(self.ledger.open_again().machine(machine));
        match row.unwrap().unwrap().world {
            World::Test(id) => id,
            World::Live => panic!("it is of the live system"),
        }
    }

    /// This person uses the old version, and has just opened it.
    pub fn moves(&self, name: &str) {
        let (id, to) = (person(name), wish("steps"));
        let change = AccessChange::MoveTo(to);
        let live = &self.live;
        run(live.change_access(&World::Live, &id, &change, school_time())).unwrap();
        self.opens(name).unwrap();
    }

    /// Nobody has opened a page for a while.
    pub fn everybody_sleeps(&self) {
        run(self.fleet.put_idle_to_sleep()).unwrap();
    }

    /// The machine that answers this person.
    pub fn opens(&self, name: &str) -> Result<MachineId, FleetError> {
        let id = person(name);
        let access = run(self.live.access(&World::Live, &id)).unwrap().unwrap();
        let serves = match access.version() {
            AppVersion::Main => main_app(OLD),
            AppVersion::Wish(version) => private(version, &id, access.epoch()),
        };
        let lease = run(self.fleet.lease(&World::Live, &serves))?;
        Ok(lease.machine().clone())
    }

    pub fn is_awake(&self, machine: &MachineId) -> bool {
        let row = run(self.ledger.open_again().machine(machine));
        row.unwrap().unwrap().state == MachineState::Running
    }

    fn old(&self) -> VersionRecord {
        self.version("steps")
    }

    pub fn version(&self, id: &str) -> VersionRecord {
        let rows = self.ledger.open_again();
        run(rows.version(&version(id))).unwrap().unwrap()
    }

    /// The release of this version has given a label another text.
    pub fn renames(&self, id: &str, from: &str, to: &str) {
        let mut row = self.version(id);
        let build = row.build.as_mut().unwrap();
        build.check = renamed(&build.check, from, to);
        run(self.ledger.save_version(&row)).unwrap();
    }

    /// The checks that ran for this wish.
    pub fn asked(&self, wish: &str) -> Vec<Check> {
        let happened = self.eyes.happened.lock().unwrap();
        let its = happened.asked.iter();
        let its = its.filter(|(of, _)| *of == Some(family(wish)));
        its.map(|(_, check)| check.clone()).collect()
    }

    fn mixed(&self, places: &Arc<Places>, turnstile: Option<&Arc<Turnstile<Waits>>>) -> Mixed {
        let live = seam(places, self.live.clone());
        let (checks, pages) = (self.eyes.clone(), self.eyes.clone());
        let checks: Arc<dyn Checks> = Arc::new(FakeChecks::new(move |check, wish, world| {
            checks.check(check, wish, world)
        }));
        let pages_of_it = self.eyes.plan.slow_own_check;
        let checks: Arc<dyn Checks> = Arc::new(SlowChecks {
            inner: checks,
            clock: self.clock.clone(),
            slowness: Box::new(move |wish, _| {
                pages_of_it.filter(|_| wish == Some(&family("steps")))
            }),
            opened: self.opened.clone(),
        });
        let pages = Arc::new(FakeApp::new(move |asked| pages.page(asked)));
        let turnstile = turnstile.cloned();
        let checks = Held {
            inner: seam(places, checks) as Arc<dyn Checks>,
            turnstile: turnstile.clone(),
        };
        let observations = Held {
            inner: seam(places, pages) as Arc<dyn Observations>,
            turnstile,
        };
        Mixed::new(Parts {
            ledger: seam(places, self.ledger.clone()),
            live: live.clone(),
            release: live,
            fleet: seam(places, self.fleet.clone()),
            releases: self.releases.clone(),
            checks: Arc::new(checks),
            observations: Arc::new(observations),
            copier: Arc::new(self.copier(places)),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
        })
    }

    /// How the test ends. Nothing of it is left then, and the live system did not notice it.
    pub fn answer(&self) -> Result<Option<OldVersionSafety>, CheckError> {
        let ended = self.test(Places::default()).unwrap();
        assert_eq!(self.worlds(), 0, "a world is left after {ended:?}");
        self.assert_live_as_before();
        ended
    }

    /// We don't know, although we tried.
    #[track_caller]
    pub fn assert_unknown(&self) {
        assert_eq!(self.answer(), Ok(None));
        assert!(self.calls().contains(&"copy_world".to_owned()));
    }

    /// It ends with a failure of our own, which costs nobody their version.
    pub fn assert_ours(&self) {
        let ended = self.answer();
        assert!(
            matches!(ended, Err(CheckError::Visit(VisitError::Store(_)))),
            "{ended:?}"
        );
    }

    pub fn did(&self) -> Vec<Did> {
        self.eyes.happened.lock().unwrap().did.clone()
    }

    /// The names of the calls to the outside in the last test.
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    pub fn worlds(&self) -> usize {
        count_worlds(&self.ledger)
    }

    /// As the end of the update does it.
    pub fn clear_up(&self) {
        let its = Retire::Worlds(MadeFor::Update(the_update()));
        run(self.fleet.retire(&its)).unwrap();
    }

    pub fn assert_live_as_before(&self) {
        let point = self.live.point(&World::Live).unwrap();
        assert_eq!((point.release(), point.gate()), (&release(OLD), Gate::Open));
        assert_eq!(self.live.migrations(&World::Live), Ok(vec![]));
        for (who, access) in run(self.live.everyone(&World::Live)).unwrap() {
            assert_eq!(*access.version(), AppVersion::Main, "{who} was moved");
        }
    }
}
