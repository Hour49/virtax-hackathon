//! The worlds of one line: the invented school, both releases, and the wish built on each of them. As in
//! `apps/control/tests/release_checks`, but every machine is sent to the container with its own files.

use crate::outside::{FakeSchools, NoLimit, Seam};
use crate::wire::{DOORMAN, Line as DataLine, Php};
use crate::{Line, kept, says};
use control::shell::data::DataEndpoint;
use control::visits::{self, Visits};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use yours_access::Access;
use yours_checks::run::Runner as CheckRunner;
use yours_core::Answer;
use yours_core::formats::check::{Check, SavedCheck, Step};
use yours_core::formats::journey::Journey;
use yours_core::formats::release::{AppSource, ImageRef, LabelRename, Migration};
use yours_core::ids::{FamilyId, MachineId, OperationId, PersonId, PointId, VersionId};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::fleet::{Fleet, NewBuild, TestWorld};
use yours_core::ports::guest::{CommandResult, DialError, Method, Page, PageRequest};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState, Switch};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::updates::{NewRelease, Worlds};
use yours_core::ports::versions::{Checks, Observations, StepRun};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, Serves, World};
use yours_testkit::build::{built, family, file, operation, release, school_time, update, version};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_updates::compare::{self, CompareInput, Comparison};
use yours_updates::copy::{self, Copier, Taken};
use yours_updates::pause::OnePause;
use yours_updates::record::{self, AppFacts, Recorder};

const OLD: &str = "release-1";
const NEW: &str = "release-2";
const UPDATE: &str = "update-1";
/// Wish 2 keeps its ticks in it. The other wishes of this list save nothing of their own.
const FAMILY: &str = "family-steps";

/// The apps keep nothing, so one container is every machine with the same files.
#[derive(Default)]
struct Hosts(Mutex<BTreeMap<MachineId, &'static str>>);

struct App {
    hosts: Arc<Hosts>,
    /// The container with the plain app of this release.
    plain: &'static str,
    line: Arc<DataLine>,
}

impl GuestApp for App {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move {
            let host = self.hosts.0.lock().unwrap().get(visit.machine).copied();
            // The fleet asks for the health of a machine before anybody can say which files it has.
            let is_health = visit.request.path == "/health";
            let host = host.or(is_health.then_some(self.plain));
            let host = host.unwrap_or_else(|| panic!("nobody said which files this machine has"));
            let line = self.line.clone();
            Php { host, line }.answer(visit).await
        })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

/// What the owner wrote down about the app, as in #167.
struct Facts {
    journeys: Vec<Journey>,
    shared_parts: Vec<String>,
    known_pages: BTreeSet<String>,
}

pub struct Stage {
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    fleet: Arc<FakeFleet>,
    clock: Arc<FakeClock>,
    ids: Arc<FakeIds>,
    copier: Copier,
    visits: Arc<Visits>,
    hosts: Arc<Hosts>,
    old: NewRelease,
    new: NewRelease,
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// With `OLD_LABEL`, the release has not renamed its label, so the owner's files name the old one too.
fn json_in(file: &Path) -> Value {
    let text = std::fs::read_to_string(file);
    let mut text = text.unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    if std::env::var("OLD_LABEL").is_ok_and(|set| !set.is_empty()) {
        text = text.replace("Due date and time", "Deadline");
    }
    serde_json::from_str(&text).unwrap()
}

fn read<T: serde::de::DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

fn release_of(id: &str, letter: &str) -> NewRelease {
    let folder = repo().join("releases").join(id);
    let manifest = json_in(&folder.join("release.json"));
    let checks = manifest["owner_checks"].as_array().unwrap().iter();
    let checks = checks.map(|one| read(&json_in(&folder.join(one["path"].as_str().unwrap()))));
    let reference = ImageRef::new(format!("class-app@sha256:{}", letter.repeat(64))).unwrap();
    NewRelease {
        id: release(id),
        previous: read(&manifest["previous"]),
        app: AppSource::Image { reference },
        migrations: read::<Vec<Migration>>(&manifest["migrations"]),
        owner_checks: checks.collect(),
        contract: read(&manifest["data_contract"]["version"]),
        keeps: read(&manifest["data_contract"]["keeps"]),
        renames: read(&manifest["operation_renames"]),
        label_renames: vec![],
    }
}

/// Release 2 has an entry that its owner has signed. This one is made up in memory for this run, and nobody has signed it.
fn not_signed((from, to): (&String, &String)) -> LabelRename {
    read(&json!({
        "from": from, "to": to, "reviewed_by": "nobody", "reviewed_at": "2026-12-25T00:00:00Z",
    }))
}

/// As an update puts it into the build on this release.
fn check_on(release: &NewRelease, frozen: &Check) -> SavedCheck {
    let saved = SavedCheck::from(frozen.clone());
    saved.for_release(&release.label_renames).unwrap()
}

fn facts() -> Facts {
    let file = json_in(&repo().join("evidence/faults/owners-journeys.json"));
    Facts {
        journeys: read(&file["journeys"]),
        shared_parts: read(&file["shared_parts"]),
        known_pages: read(&file["known_pages"]),
    }
}

/// For a wish without a check: a journey has to begin somewhere, and somebody has to use the version.
fn only_opens() -> Check {
    read(&json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [{ "open": "/" }, { "expect_status": 200 }] }],
    }))
}

fn people_of<'a>(checks: impl IntoIterator<Item = &'a Check>) -> BTreeSet<PersonId> {
    let scenes = checks.into_iter().flat_map(|check| check.scenes.as_slice());
    scenes.map(|scene| scene.person.clone()).collect()
}

fn visits(
    access: &Arc<Access>,
    platform: &Arc<FakePlatform>,
    ledger: &Arc<FakeLedger>,
    live: &Arc<FakeLive>,
    clock: &Arc<FakeClock>,
    ids: &Arc<FakeIds>,
) -> Visits {
    let outside = visits::Outside {
        live: live.clone(),
        release: live.clone(),
        ledger: ledger.clone(),
        access: access.clone(),
        dialer: platform.clone(),
        clock: clock.clone(),
        ids: ids.clone(),
    };
    Visits::new(outside, visits::Settings::new(school_time()))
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
    let schools = Seam {
        inner: Arc::new(FakeSchools(platform.clone(), database.clone())),
        places: Arc::new(Places::default()),
    };
    Copier::new(copy::Parts {
        runner: Arc::new(Runner::new(log, Arc::new(NoHook))),
        ledger: ledger.clone(),
        release: live.clone(),
        pages: Arc::new(FakeGate::default()),
        points: database.clone(),
        database: database.clone(),
        fleet: fleet.clone(),
        connections: Arc::new(connections),
        schools: Arc::new(schools),
        limit: Arc::new(NoLimit),
        one_pause: OnePause::default(),
    })
}

/// One of the five worlds.
struct Wanted<'a> {
    release: &'a NewRelease,
    host: &'a str,
    /// `None`: the plain app.
    version: Option<&'a VersionId>,
    people: BTreeSet<PersonId>,
}

impl Stage {
    pub async fn new(line: &Line) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let mut school = School::invented();
        school.extras.extend(line.saved_before.iter().cloned());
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
        let endpoint = DataEndpoint::new(Secret::new(DOORMAN.to_owned()), access.clone());
        let data = DataLine::to(endpoint);
        let hosts = Arc::<Hosts>::default();
        let (old, mut new) = (release_of(OLD, "a"), release_of(NEW, "b"));
        new.label_renames = line.renamed_labels.iter().map(not_signed).collect();
        for (one, plain) in [(&old, "old"), (&new, "new")] {
            let app = App {
                hosts: hosts.clone(),
                plain,
                line: data.clone(),
            };
            fleet
                .add_app(&one.app, Arc::new(app), Inside::default())
                .unwrap();
            let school = fleet.capture_school(&one.id).await.unwrap();
            let base = fleet.build_base(&one.id, &one.app, &school).await;
            base.unwrap();
        }
        let visits = visits(&access, &platform, &ledger, &live, &clock, &ids);
        let copier = copier(&platform, &ledger, &live, &database, &fleet).await;
        let taken = copier.take(&update(UPDATE), &operation("copy-1")).await;
        assert!(matches!(taken, Ok(Taken::Point(_))), "{taken:?}");
        let stage = Self {
            ledger,
            live,
            fleet,
            clock,
            ids,
            copier,
            visits: Arc::new(visits),
            hosts,
            old,
            new,
        };
        for release in [&stage.old, &stage.new] {
            stage.puts_in(release, line).await;
        }
        stage
    }

    /// The wish as a version of this release. What it really has is in its container.
    async fn puts_in(&self, release: &NewRelease, line: &Line) {
        let base = self.ledger.base(&release.id).await.unwrap().unwrap();
        let id = version_on(release);
        let build = NewBuild {
            version: id.clone(),
            parent: base.point,
            files: vec![file("pages/wish.php", &line.id)],
        };
        let mut row = built(id.as_str());
        row.family = family(FAMILY);
        let its = row.build.as_mut().unwrap();
        its.clean_point = self.fleet.publish(&build).await.unwrap();
        its.release = release.id.clone();
        if let Some(check) = &line.check {
            its.check = check_on(release, check);
        }
        self.ledger.save_version(&row).await.unwrap();
    }

    /// As an update makes it (`run/worlds.rs`): its people use the app that runs there.
    async fn world(&self, wanted: &Wanted<'_>) -> TestWorld {
        let id = &wanted.release.id;
        let (point, serves): (PointId, Serves) = match wanted.version {
            None => {
                let base = self.ledger.base(id).await.unwrap().unwrap();
                let release = id.clone();
                (base.point, Serves::Everyone { release })
            }
            Some(version) => {
                let row = self.ledger.version(version).await.unwrap().unwrap();
                let version = version.clone();
                (row.build.unwrap().clean_point, Serves::Shared { version })
            }
        };
        let world = self.copier.world(&update(UPDATE), &point, &serves).await;
        let world = world.unwrap();
        // There are a few dozen names in one run.
        let host: &'static str = Box::leak(wanted.host.to_owned().into_boxed_str());
        self.hosts.0.lock().unwrap().insert(world.app.clone(), host);

        let its = World::Test(world.id.clone());
        if *id == self.new.id {
            let migrated = self.live.migrate(&its, &self.new.migrations).await;
            migrated.unwrap();
            let everyone = self.live.everyone(&its).await.unwrap().into_iter();
            let switch = Switch {
                operation: OperationId::random(&*self.ids),
                from: self.old.id.clone(),
                to: self.new.id.clone(),
                people: everyone.map(|(one, _)| (one, AppVersion::Main)).collect(),
            };
            self.live.switch(&its, &switch).await.unwrap();
        }
        self.live.open_gate(&its).await.unwrap();
        let to = AccessChange::MoveTo(serves.app_version());
        for person in &wanted.people {
            let moved = self.live.change_access(&its, person, &to, school_time());
            moved.await.unwrap();
        }
        world
    }

    /// Runs these checks one after the other in a fresh world with the tested version.
    async fn checks(&self, line: &Line, checks: &[Check], wish: Option<&FamilyId>) -> Vec<Value> {
        let version = version_on(&self.new);
        let world = self
            .world(&Wanted {
                release: &self.new,
                host: &line.new_with_wish,
                version: Some(&version),
                people: people_of(checks),
            })
            .await;
        let runner = CheckRunner::new(self.visits.clone()).unwrap();
        let mut said = Vec::new();
        for check in checks {
            said.push(says::check(check, &runner.run(check, wish, &world).await));
        }
        self.copier.drop_world(&world.id).await.unwrap();
        said
    }

    /// The difference of this line is on the page that it names, and not in the right version.
    pub async fn prove(&self, line: &Line) {
        self.prove_by_a_check(line).await;
        let Some(proof) = &line.proof else { return };
        let version = version_on(&self.new);
        for (host, wanted) in [
            (&line.right, !proof.is_there),
            (&line.new_with_wish, proof.is_there),
        ] {
            let world = self
                .world(&Wanted {
                    release: &self.new,
                    host,
                    version: Some(&version),
                    people: [proof.person.clone()].into(),
                })
                .await;
            let request = PageRequest {
                method: Method::Get,
                path: proof.open.clone(),
                headers: vec![],
                body: vec![],
            };
            let seen = self.visits.visit(&world.app, &proof.person, &request).await;
            let page = seen.unwrap().page;
            let body = String::from_utf8(page.body).unwrap();
            let is_there = body.contains(&proof.text);
            assert_eq!(page.status, 200, "{}: {host}", line.id);
            assert_eq!(is_there, wanted, "{}: {host} is not as said", line.id);
            self.copier.drop_world(&world.id).await.unwrap();
        }
    }

    async fn prove_by_a_check(&self, line: &Line) {
        let Some(check) = &line.only_the_right_one_passes else {
            return;
        };
        let version = version_on(&self.new);
        let runner = CheckRunner::new(self.visits.clone()).unwrap();
        for (host, passes) in [(&line.right, true), (&line.new_with_wish, false)] {
            let wanted = Wanted {
                release: &self.new,
                host,
                version: Some(&version),
                people: people_of([check]),
            };
            let world = self.world(&wanted).await;
            let ran = runner.run(check, None, &world).await.unwrap();
            assert_eq!(ran.passed(check), passes, "{}: {host}: {ran:?}", line.id);
            for step in &ran.steps {
                let StepRun::Failed(failure) = step else {
                    continue;
                };
                let at = |number: u64| usize::try_from(number).unwrap() - 1;
                let scene = &check.scenes.as_slice()[at(failure.scene.into())];
                let step = &scene.steps.as_slice()[at(failure.step.into())];
                let is_expected = matches!(step, Step::Expect(_));
                assert!(is_expected, "{}: {host}: {failure:?}", line.id);
            }
            self.copier.drop_world(&world.id).await.unwrap();
        }
    }

    /// The real recorder and the real comparison, with or without the owner's journeys.
    async fn compares(&self, checks: [&Check; 2], line: &Line, journeys: bool) -> Value {
        let (on_old, on_new) = (version_on(&self.old), version_on(&self.new));
        let author = [line.author.clone()].into();
        let players: Vec<_> = people_of(checks).union(&author).cloned().collect();
        let mut worlds = Vec::new();
        for (release, host, version) in [
            (&self.old, &line.old, None),
            (&self.old, &line.old, None),
            (&self.old, &line.old_with_wish, Some(&on_old)),
            (&self.new, &line.new, None),
            (&self.new, &line.new_with_wish, Some(&on_new)),
        ] {
            let wanted = Wanted {
                release,
                host,
                version,
                people: players.iter().cloned().collect(),
            };
            worlds.push(self.world(&wanted).await);
        }
        let outside = record::Outside {
            observations: self.visits.clone(),
            names: self.live.clone(),
            clock: self.clock.clone(),
            compare: compare::compare,
        };
        let facts = facts();
        let app = AppFacts {
            journeys: if journeys { facts.journeys } else { vec![] },
            shared_parts: facts.shared_parts,
            known_pages: facts.known_pages,
        };
        let recorder = Recorder::new(outside, app, record::Limits::default()).unwrap();
        let [old, old_again, old_with_wish, new, new_with_wish] = &worlds[..] else {
            panic!("five worlds");
        };
        let five = Worlds {
            old_check: checks[0],
            new_check: checks[1],
            people: &players,
            release: &self.new,
            old,
            old_again,
            old_with_wish,
            new,
            new_with_wish,
        };
        let mut input = recorder.record(&five).await.unwrap();
        // Without them the rule about names knows nobody, so the owner is asked about F13 and F14.
        if std::env::var("ASK_ABOUT_NAMES").is_ok_and(|set| !set.is_empty()) {
            input.people.clear();
        }
        for world in &worlds {
            self.copier.drop_world(&world.id).await.unwrap();
        }
        let found = compare::compare(&input);
        if journeys {
            keeps(line, &input, &found);
        }
        says::comparison(&input, &found)
    }

    pub async fn all_detectors(&self, line: &Line) -> Value {
        let steps = line.check.clone().unwrap_or_else(only_opens);
        let [on_old, on_new] = [&self.old, &self.new].map(|release| check_on(release, &steps));
        let both = [on_old.to_run(), on_new.to_run()];
        let mut wish = Vec::new();
        if line.check.is_some() {
            for _ in 0..2 {
                let one = std::slice::from_ref(on_new.to_run());
                wish.extend(self.checks(line, one, Some(&family(FAMILY))).await);
            }
        }
        json!({
            "id": line.id,
            "wish": line.wish,
            "checks_of_the_app": self.checks(line, &self.new.owner_checks, None).await,
            "check_of_the_wish": wish,
            "comparison": self.compares(both, line, false).await,
            "comparison_with_the_owners_journeys": self.compares(both, line, true).await,
        })
    }
}

/// For the page "Try to get a mistake past us" (spec 09), with `KEEP`: its two steps, and what the comparison said about
/// them with all steps there. `run.sh` makes one file of both lines.
fn keeps(line: &Line, input: &CompareInput, found: &Comparison) {
    let folder = std::env::var_os("FAULTS_KEPT").filter(|folder| !folder.is_empty());
    let Some(folder) = folder.filter(|_| ["W01", "H10"].contains(&line.id.as_str())) else {
        return;
    };
    let steps = kept::on_the_page(input);
    let steps = steps.unwrap_or_else(|| panic!("{}: a step of the page is not there", line.id));
    let text = kept::keep(input, &steps);
    let text = text.unwrap_or_else(|step| panic!("{}: not in every world: {step:?}", line.id));
    let whole: Value = serde_json::from_str(&text).unwrap();
    let said = steps.map(|step| says::verdict(&found.steps[&step]));
    let file = Path::new(&folder).join(format!("kept-{}.json", line.id));
    std::fs::write(file, json!({ "said": said, "kept": whole }).to_string()).unwrap();
}

fn version_on(release: &NewRelease) -> VersionId {
    version(&format!("wish-on-{}", release.id))
}
