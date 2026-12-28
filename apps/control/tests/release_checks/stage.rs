//! The school of a test, with both releases of the class app.

use crate::outside::{FakeSchools, NoLimit, Seam};
use crate::wire::{DOORMAN, Line, Php};
use control::shell::data::DataEndpoint;
use control::visits::{self, Visits};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use yours_access::Access;
use yours_checks::run::Runner as CheckRunner;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{MachineId, OperationId, PersonId, TestWorldId};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild, TestWorld};
use yours_core::ports::guest::{Method, Page, PageRequest};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{LiveStore, ReleaseState, StoreError, Switch};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::updates::{NewRelease, OldWithNew, Worlds};
use yours_core::ports::versions::{CheckError, Checks, Observation, Observations, VisitError};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::OldVersionSafety;
use yours_testkit::build::{built, file, operation, release, school_time, update, version};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::Inside;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::FakeReleases;
use yours_updates::compare::{self, CompareInput};
use yours_updates::copy::{self, Copier, Taken};
use yours_updates::old_version::{Mixed, Parts};
use yours_updates::pause::OnePause;
use yours_updates::record::{self, Recorder};

pub const OLD: &str = "release-1";
pub const NEW: &str = "release-2";
const UPDATE: &str = "update-1";

/// What is wrong with the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breaks {
    Nothing,
    /// This page has nothing on it for people of this role.
    Empties(&'static str, &'static str),
    /// A form of this page is answered as always, and nothing is saved.
    Loses(&'static str, &'static str),
    /// A parent finds no message that a pupil wrote.
    HidesTheChildsMessages,
    /// A pupil's message is for everybody, whatever the pupil chose.
    ForgetsTheChoice,
    /// The menu has no such link for people of this role.
    HidesLink(&'static str, &'static str),
}

pub fn role_of(person: &str) -> &str {
    person.split_once('-').unwrap().0
}

/// A wish that nobody has to build: it puts a word at the end of every message and every piece of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signs {
    All,
    /// It was built again, and this is wrong with it.
    OnlyMessages,
    WithAnotherWord,
    AndTellsNobody,
}

impl Signs {
    /// What the app gets in place of the form. `None`: it says that it is saved, and saves nothing.
    fn form(self, body: &[u8]) -> Option<Vec<u8>> {
        let body = std::str::from_utf8(body).unwrap();
        let word = match self {
            Self::WithAnotherWord => "+Bye.",
            Self::All | Self::OnlyMessages | Self::AndTellsNobody => "+Thanks.",
        };
        let sign = |field: &str| {
            let is_signed = field.starts_with("text=")
                || field.starts_with("work=") && self != Self::OnlyMessages;
            let word = if is_signed { word } else { "" };
            format!("{field}{word}")
        };
        let fields = body.split('&').map(sign).collect::<Vec<_>>();
        (self != Self::AndTellsNobody || !body.contains("text="))
            .then(|| fields.join("&").into_bytes())
    }
}

/// The real visits to an app with one fault.
struct Meddler {
    visits: Visits,
    /// What a version in one of these machines does with each message and each piece of work.
    versions: Mutex<BTreeMap<MachineId, Signs>>,
    breaks: Mutex<Breaks>,
    /// Who sent a form to which address.
    sent: Mutex<Vec<(String, String)>>,
}

impl Meddler {
    fn new(outside: visits::Outside) -> Self {
        let settings = visits::Settings::new(school_time());
        Self {
            visits: Visits::new(outside, settings),
            versions: Mutex::default(),
            breaks: Mutex::new(Breaks::Nothing),
            sent: Mutex::default(),
        }
    }
}

/// As the app answers a form that it has saved.
fn sent_to(address: String) -> Page {
    Page {
        status: 303,
        headers: vec![("location".to_owned(), address)],
        body: vec![],
    }
}

/// What is between the tags of `main` goes through `change`.
fn change_main(page: &mut Page, change: impl FnOnce(&str) -> String) {
    let text = String::from_utf8(page.body.clone()).unwrap();
    let (before, rest) = text.split_once("<main").unwrap();
    let (tag, rest) = rest.split_once('>').unwrap();
    let (inside, after) = rest.split_once("</main>").unwrap();
    page.body = format!("{before}<main{tag}>{}</main>{after}", change(inside)).into_bytes();
}

fn without_link(page: &mut Page, link: &str) {
    let text = String::from_utf8(page.body.clone()).unwrap();
    let (before, rest) = text.split_once("<nav").unwrap();
    let (menu, after) = rest.split_once("</nav>").unwrap();
    let end = format!(">{link}</a>");
    let kept = menu.lines().map(|line| match line.rfind("<a ") {
        Some(start) if line.ends_with(&end) => &line[..start],
        _ => line,
    });
    let kept: Vec<_> = kept.collect();
    page.body = format!("{before}<nav{}</nav>{after}", kept.join("\n")).into_bytes();
}

/// Without the messages that a pupil wrote. These two are the teachers.
fn without_pupils(inside: &str) -> String {
    let mut parts = inside.split("<li class=\"panel\" id=\"message-");
    let mut kept = parts.next().unwrap().to_owned();
    for part in parts {
        let writer = part.split_once("<strong>").unwrap().1.trim_start();
        if ["Mira Lumen", "Toma Brin"]
            .iter()
            .any(|name| writer.starts_with(name))
        {
            kept += "<li class=\"panel\" id=\"message-";
            kept += part;
        }
    }
    kept
}

impl Observations for Meddler {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async move {
            let breaks = *self.breaks.lock().unwrap();
            let role = role_of(person.as_str());
            let path = request.path.split('?').next().unwrap();
            let mut request = request.clone();
            if request.method == Method::Post {
                let sent = (person.as_str().to_owned(), request.path.clone());
                self.sent.lock().unwrap().push(sent);
                if breaks == Breaks::Loses(role_name(role), page_name(path)) {
                    let to = match path {
                        "/new-assignment" => "/assignments".to_owned(),
                        _ => request.path.clone(),
                    };
                    return Ok(Observation {
                        page: sent_to(to),
                        operations: vec![],
                        form_id: None,
                    });
                }
                if breaks == Breaks::ForgetsTheChoice {
                    let body = String::from_utf8(request.body).unwrap();
                    let fields = body
                        .split('&')
                        .filter(|one| !one.starts_with("teacher_only="));
                    request.body = fields.collect::<Vec<_>>().join("&").into_bytes();
                }
            }
            let signs = self.versions.lock().unwrap().get(machine).copied();
            if let (Method::Post, Some(signs)) = (request.method, signs) {
                let Some(body) = signs.form(&request.body) else {
                    return Ok(Observation {
                        page: sent_to(request.path),
                        operations: vec![],
                        form_id: None,
                    });
                };
                request.body = body;
            }
            let mut seen = self.visits.visit(machine, person, &request).await?;
            if seen.page.status == 200 {
                if breaks == Breaks::Empties(role_name(role), page_name(path)) {
                    change_main(&mut seen.page, |_| String::new());
                }
                if (breaks, role, path) == (Breaks::HidesTheChildsMessages, "parent", "/messages") {
                    change_main(&mut seen.page, without_pupils);
                }
                if let Breaks::HidesLink(of, link) = breaks
                    && of == role
                {
                    without_link(&mut seen.page, link);
                }
            }
            Ok(seen)
        })
    }

    fn record<'a>(
        &'a self,
        world: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        self.visits.record(world, person, record)
    }
}

/// The same text, with the life of the tables in `main.rs`.
fn role_name(role: &str) -> &'static str {
    let all = ["pupil", "teacher", "parent"];
    all.into_iter().find(|one| *one == role).unwrap()
}

fn page_name(path: &str) -> &'static str {
    let mut all = crate::pages_of(NEW).into_iter().map(|(_, page)| page);
    all.find(|page| *page == path).unwrap_or("another page")
}

pub struct Stage {
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    fleet: Arc<FakeFleet>,
    clock: Arc<FakeClock>,
    ids: Arc<FakeIds>,
    copier: Arc<Copier>,
    observations: Arc<Meddler>,
    checks: Arc<dyn Checks>,
    old: NewRelease,
    new: NewRelease,
}

/// As it is in the repo.
fn release_of(id: &str, letter: &str) -> NewRelease {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../releases")
        .join(id);
    let read = |path: &str| {
        let bytes = std::fs::read(folder.join(path));
        bytes.unwrap_or_else(|error| panic!("{id}/{path}: {error}"))
    };
    let manifest: Value = serde_json::from_slice(&read("release.json")).unwrap();
    let checks = manifest["owner_checks"].as_array().unwrap().iter();
    let checks = checks.map(|one| -> Check {
        serde_json::from_slice(&read(one["path"].as_str().unwrap())).unwrap()
    });
    let part = |value: &Value| value.clone();
    let contract = &manifest["data_contract"];
    let reference = ImageRef::new(format!("class-app@sha256:{}", letter.repeat(64))).unwrap();
    NewRelease {
        id: release(id),
        previous: serde_json::from_value(part(&manifest["previous"])).unwrap(),
        app: AppSource::Image { reference },
        migrations: serde_json::from_value::<Vec<Migration>>(part(&manifest["migrations"]))
            .unwrap(),
        owner_checks: checks.collect(),
        contract: serde_json::from_value(part(&contract["version"])).unwrap(),
        keeps: serde_json::from_value(part(&contract["keeps"])).unwrap(),
        renames: serde_json::from_value(part(&manifest["operation_renames"])).unwrap(),
        label_renames: vec![],
        endless_pages: [].into(),
    }
}

fn seam<T: ?Sized>(inner: Arc<T>) -> Arc<Seam<T>> {
    let places = Arc::new(Places::default());
    Arc::new(Seam { inner, places })
}

async fn copier(
    platform: &Arc<FakePlatform>,
    ledger: &Arc<FakeLedger>,
    live: &Arc<FakeLive>,
    database: &Arc<FakeDatabase>,
    fleet: &Arc<FakeFleet>,
) -> Copier {
    let connections = FakeConnections::new(platform.clone(), live.clone());
    connections.starts_with(World::Live, database.machine().await.unwrap());
    let log: Arc<dyn OperationLog> = ledger.clone();
    Copier::new(copy::Parts {
        runner: Arc::new(Runner::new(log, Arc::new(NoHook))),
        ledger: ledger.clone(),
        release: live.clone(),
        pages: Arc::new(FakeGate::default()),
        points: database.clone(),
        database: database.clone(),
        fleet: fleet.clone(),
        connections: Arc::new(connections),
        schools: seam(Arc::new(FakeSchools(platform.clone(), database.clone()))),
        limit: Arc::new(NoLimit),
        one_pause: OnePause::default(),
    })
}

impl Stage {
    pub async fn new() -> Self {
        Self::in_school(School::invented()).await
    }

    /// The live school is this one, and each world is a copy of it.
    pub async fn in_school(school: School) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = Arc::new(FakeLive::new(school, release(OLD)));
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let database = Arc::new(database.unwrap());
        let clock = Arc::new(FakeClock::new(school_time()));
        let ids = Arc::new(FakeIds::default());
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone())
            .with_live(live.clone())
            .with_database(database.clone());
        let fleet = Arc::new(fleet);

        let access = Arc::new(Access::new(
            Secret::new([3; 32]),
            clock.clone(),
            ledger.clone(),
            live.clone(),
            vec![],
        ));
        let endpoint = DataEndpoint::new(Secret::new(DOORMAN.to_owned()), access.clone(), None);
        let line = Line::to(endpoint);
        let (old, new) = (release_of(OLD, "a"), release_of(NEW, "b"));
        for (one, host) in [(&old, OLD), (&new, NEW)] {
            let line = line.clone();
            let app = Arc::new(Php { host, line });
            fleet.add_app(&one.app, app, Inside::default()).unwrap();
            let school = fleet.capture_school(&one.id).await.unwrap();
            let base = fleet.build_base(&one.id, &one.app, &school).await;
            base.unwrap();
        }

        let visits = visits::Outside {
            live: live.clone(),
            release: live.clone(),
            ledger: ledger.clone(),
            access,
            dialer: platform.clone(),
            clock: clock.clone(),
            ids: ids.clone(),
        };
        let observations = Arc::new(Meddler::new(visits));
        let checks = CheckRunner::new(observations.clone()).unwrap();
        let copier = copier(&platform, &ledger, &live, &database, &fleet).await;
        let taken = copier.take(&update(UPDATE), &operation("copy-1")).await;
        assert!(matches!(taken, Ok(Taken::Point(_))), "{taken:?}");
        Self {
            ledger,
            live,
            fleet,
            clock,
            ids,
            copier: Arc::new(copier),
            observations,
            checks: Arc::new(checks),
            old,
            new,
        }
    }

    /// Every form that somebody sent to the app: who, and the address.
    pub fn sent(&self) -> Vec<(String, String)> {
        self.observations.sent.lock().unwrap().clone()
    }

    /// What an update to this release says about its plain app if the live school is this one. All of the owner's checks
    /// run on the invented school, and those that only read run on a copy of the live data too (spec 05, "Which data a
    /// test has").
    pub async fn update_fails(id: &str, live: School) -> Option<String> {
        let in_the_school = Self::new().await.fails(id, Breaks::Nothing).await;
        let mut stage = Self::in_school(live).await;
        for release in [&mut stage.old, &mut stage.new] {
            let checks = &mut release.owner_checks;
            checks.retain(|check| !check.is_only_for_the_school());
        }
        assert!(!stage.release(id).owner_checks.is_empty(), "nothing reads");
        let on_live_data = stage.fails(id, Breaks::Nothing).await;
        in_the_school.or(on_live_data)
    }

    /// Runs the checks of this release, one after the other, on its plain app in a fresh world. `Some`: what
    /// did not pass.
    pub async fn fails(&self, id: &str, breaks: Breaks) -> Option<String> {
        *self.observations.breaks.lock().unwrap() = breaks;
        let world = self.world(id).await;
        let release = self.release(id);
        let mut failed = None;
        for (number, check) in (1..).zip(&release.owner_checks) {
            match self.checks.run(check, None, &world).await {
                Ok(run) if run.passed(check) => {}
                Ok(run) => failed = Some(format!("check {number}: {run:?}")),
                Err(CheckError::NotTyped { .. }) => {
                    failed = Some(format!("check {number}: a link is missing"))
                }
                Err(error) => panic!("{id}, check {number}: {error:?}"),
            }
        }
        self.copier.drop_world(&world.id).await.unwrap();
        failed
    }

    fn release(&self, id: &str) -> &NewRelease {
        if id == NEW { &self.new } else { &self.old }
    }

    /// A fresh one with the plain app of this release.
    async fn world(&self, id: &str) -> TestWorld {
        let release = self.release(id);
        let base = self.ledger.base(&release.id).await.unwrap().unwrap();
        let serves = Serves::Everyone {
            release: release.id.clone(),
        };
        let made = self
            .copier
            .world(&update(UPDATE), &base.point, &serves)
            .await;
        let world = made.unwrap();
        let its = World::Test(world.id.clone());
        if id == NEW {
            self.live.migrate(&its, &release.migrations).await.unwrap();
            let everyone = self.live.everyone(&its).await.unwrap();
            let switch = Switch {
                operation: OperationId::random(&*self.ids),
                from: self.old.id.clone(),
                to: release.id.clone(),
                people: everyone
                    .into_iter()
                    .map(|(person, _)| (person, AppVersion::Main))
                    .collect(),
            };
            self.live.switch(&its, &switch).await.unwrap();
        }
        self.live.open_gate(&its).await.unwrap();
        world
    }

    /// The real recorder and the real comparison, with the first release as the old app and the second one as the
    /// new one. In both, a version has the wish that signs. `again` is what it does after it was built again.
    pub async fn compares(&self, check: &Check, again: Signs) -> CompareInput {
        let app = record::AppFacts {
            shared_parts: ["head", "header", "nav", "footer"].map(Into::into).into(),
            ..Default::default()
        };
        let signs = [None, None, Some(Signs::All), None, Some(again)];
        self.records([OLD, OLD, OLD, NEW, NEW], signs, check, app)
            .await
    }

    /// The same with any five worlds, in the order A, A2, A+, B, B+, and with what the owner says about the app.
    pub async fn records(
        &self,
        releases: [&str; 5],
        signs: [Option<Signs>; 5],
        check: &Check,
        app: record::AppFacts,
    ) -> CompareInput {
        let mut worlds = Vec::new();
        for (id, signs) in releases.into_iter().zip(signs) {
            let world = self.world(id).await;
            let mut versions = self.observations.versions.lock().unwrap();
            versions.extend(signs.map(|signs| (world.app.clone(), signs)));
            worlds.push(world);
        }
        let outside = record::Outside {
            observations: self.observations.clone(),
            names: self.live.clone(),
            clock: self.clock.clone(),
            compare: compare::compare,
        };
        let recorder = Recorder::new(outside, app, record::Limits::default()).unwrap();
        let [old, old_again, old_with_wish, new, new_with_wish] = &worlds[..] else {
            panic!("five worlds");
        };
        let scenes = check.scenes.as_slice().iter();
        let people: Vec<_> = scenes.map(|scene| scene.person.clone()).collect();
        let five = Worlds {
            old_check: check,
            new_check: check,
            people: &people,
            release: &self.new,
            old,
            old_again,
            old_with_wish,
            new,
            new_with_wish,
        };
        let input = recorder.record(&five).await.unwrap();
        for world in &worlds {
            self.copier.drop_world(&world.id).await.unwrap();
        }
        input
    }

    /// The real test of an old version. Its app is the plain one, with a check that only looks at a page.
    pub async fn old_with_new(&self) -> Result<Option<OldVersionSafety>, CheckError> {
        let base = self.ledger.base(&self.old.id).await.unwrap().unwrap();
        let build = NewBuild {
            version: version("plain"),
            parent: base.point,
            files: vec![file("pages/plain.php", "nothing")],
        };
        let mut row = built("plain");
        row.parent = AppVersion::Main;
        let its = row.build.as_mut().unwrap();
        its.clean_point = self.fleet.publish(&build).await.unwrap();
        its.release = self.old.id.clone();
        its.check = serde_json::from_value(json!({
            "version": 1,
            "names": { "links": [], "headings": [], "labels": [], "records": [] },
            "scenes": [{ "as": "pupil-6", "steps": [{ "open": "/" }, { "expect_status": 200 }] }],
        }))
        .unwrap();
        self.ledger.save_version(&row).await.unwrap();

        let releases = FakeReleases::default();
        releases.add(self.old.clone());
        let mixed = Mixed::new(Parts {
            ledger: self.ledger.clone(),
            live: self.live.clone(),
            release: self.live.clone(),
            fleet: self.fleet.clone(),
            releases: Arc::new(releases),
            checks: self.checks.clone(),
            observations: self.observations.clone(),
            copier: self.copier.clone(),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
        });
        mixed.test(&update(UPDATE), &row, &self.new).await
    }
}
