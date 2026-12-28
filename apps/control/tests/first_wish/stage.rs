//! The school of a wish, with the main app as real PHP.

use crate::wire::{DOORMAN, Line, Php};
use control::shell::data::DataEndpoint;
use control::visits::{self, Visits};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use yours_access::Access;
use yours_checks::run::Runner as CheckRunner;
use yours_core::Answer;
use yours_core::access::Role;
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::formats::check::Check;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::operation::{NoHook, Runner, StepState};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::{Fleet, MadeFor, Retire, TestWorld, WorldCopy};
use yours_core::ports::guest::{CommandResult, DialError, Method, Page, PageRequest, Workspace};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState};
use yours_core::ports::model::Model;
use yours_core::ports::versions::{CheckError, CheckRun, Checks, Observations};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::WishWords;
use yours_testkit::build::{asked, family, operation, person, release, school_time, version};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{GuestApp, Inside, Visit};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_wishes::build::{Builder, End, NewWish, NotYet, Ports, Settings};
use yours_wishes::change::apply;

const RELEASE: &str = "release-1";
const WISH: &str = "first-wish";
/// The records of a wish are kept under it. The test school has some of `family-steps`, and the prompt names `f7c2`.
const FAMILY: &str = "k4m9";
/// The folders of the app that a change can reach.
const FOLDERS: [&str; 3] = ["lib", "pages", "public"];

pub type Files = BTreeMap<FilePath, Vec<u8>>;

/// The class app in one container, which is every fake machine in turn: before a machine answers, the container
/// gets exactly its files. That holds for one wish at a time.
struct Container {
    name: String,
    php: Php,
    /// How often it got files, and the ones that it has.
    has: Mutex<(u64, Files)>,
}

impl Container {
    fn command(&self, user: &str, command: &[&str], input: &[u8]) -> Output {
        let mut docker = Command::new("docker");
        docker.args(["exec", "-i", "-u", user, "-w", "/var/www/html", &self.name]);
        docker.args(command);
        docker.stdin(Stdio::piped());
        docker.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut running = docker.spawn().unwrap();
        running.stdin.take().unwrap().write_all(input).unwrap();
        running.wait_with_output().unwrap()
    }

    fn load(&self, files: &Files) {
        let mut has = self.has.lock().unwrap();
        if has.1 == *files {
            return;
        }
        has.0 += 1;
        let mut tar = tar::Builder::new(Vec::new());
        for (path, content) in files {
            let mut head = tar::Header::new_gnu();
            head.set_size(content.len() as u64);
            head.set_mode(0o644);
            // PHP keeps a file that it has read until the time of the file is another one.
            head.set_mtime(1_700_000_000 + has.0);
            tar.append_data(&mut head, path.as_str(), &content[..])
                .unwrap();
        }
        let tar = tar.into_inner().unwrap();
        let script = "rm -r lib pages public && tar -x";
        let done = self.command("root", &["sh", "-c", script], &tar);
        assert!(done.status.success(), "{done:?}");
        has.1.clone_from(files);
    }
}

impl GuestApp for Container {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        let files = visit.inside.lock().unwrap().files.clone();
        self.load(&files);
        self.php.answer(visit)
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        self.load(&inside.files);
        let command: Vec<_> = command.iter().map(String::as_str).collect();
        let done = self.command("www-data", &command, b"");
        CommandResult {
            exit_code: done.status.code().unwrap(),
            output: [done.stdout, done.stderr].concat(),
            truncated: false,
        }
    }
}

/// Who asks, and their words.
pub struct Wish {
    pub role: Role,
    pub author: &'static str,
    pub words: String,
}

impl Wish {
    pub fn first() -> Self {
        let words =
            "Show me the tasks that I haven't handed in yet, the one that is due soonest first.";
        Self::of("pupil", words)
    }

    /// One of the ten frozen wishes. Nothing but the role and the words leaves that file.
    pub fn frozen(number: &str) -> Self {
        let all = include_str!("../../../../evidence/plans/wishes.md");
        let its = all
            .split("\n## Wish ")
            .find_map(|one| one.strip_prefix(&format!("{number}: ")));
        let its = its.unwrap_or_else(|| panic!("there is no wish {number}"));
        let role = its.split_once(',').unwrap().0;
        let words = its
            .split_once("\n> \"")
            .unwrap()
            .1
            .split_once("\"\n")
            .unwrap()
            .0;
        Self::of(role, words)
    }

    fn of(role: &str, words: &str) -> Self {
        let (role, author) = match role {
            "pupil" => (Role::Pupil, "pupil-1"),
            "teacher" => (Role::Teacher, "teacher-1"),
            "parent" => (Role::Parent, "parent-1"),
            other => panic!("nobody is a {other}"),
        };
        Self {
            role,
            author,
            words: words.to_owned(),
        }
    }
}

/// The main app as it is in the repo.
pub fn app() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests/class-app");
    let mut files = Files::new();
    for folder in FOLDERS {
        for entry in std::fs::read_dir(root.join(folder)).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            let path = FilePath::new(format!("{folder}/{name}")).unwrap();
            files.insert(path, std::fs::read(entry.path()).unwrap());
        }
    }
    files
}

/// Every file that the change touches, as it is after it.
pub fn changed(change: &Change) -> Vec<SourceFile> {
    let files = app().into_iter();
    let files = files.map(|(path, content)| SourceFile { path, content });
    apply(&files.collect::<Vec<_>>(), change.as_slice()).unwrap()
}

pub struct Stage {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    fleet: Arc<FakeFleet>,
    connections: Arc<FakeConnections>,
    clock: Arc<FakeClock>,
    visits: Arc<Visits>,
}

impl Stage {
    pub async fn new() -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = Arc::new(FakeLive::new(School::invented(), release(RELEASE)));
        let clock = Arc::new(FakeClock::new(school_time()));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        let fleet = Arc::new(fleet.with_live(live.clone()));
        let access = Arc::new(Access::new(
            Secret::new([3; 32]),
            clock.clone(),
            ledger.clone(),
            live.clone(),
            vec![],
        ));
        let endpoint = DataEndpoint::new(Secret::new(DOORMAN.to_owned()), access.clone(), None);
        let host = std::env::var("CLASS_APP_HOST").unwrap();
        let container = Container {
            name: std::env::var("CLASS_APP_NAME").unwrap(),
            php: Php {
                // The tests are two in one program.
                host: host.leak(),
                line: Line::to(endpoint),
            },
            has: Mutex::default(),
        };
        let image = format!("class-app@sha256:{}", "a".repeat(64));
        let reference = ImageRef::new(image).unwrap();
        let source = AppSource::Image { reference };
        let inside = Inside {
            files: app(),
            ..Inside::default()
        };
        fleet.add_app(&source, Arc::new(container), inside).unwrap();
        let school = fleet.capture_school(&release(RELEASE)).await.unwrap();
        let base = fleet.build_base(&release(RELEASE), &source, &school).await;
        base.unwrap();
        let visits = visits::Outside {
            live: live.clone(),
            release: live.clone(),
            ledger: ledger.clone(),
            access,
            dialer: platform.clone(),
            clock: clock.clone(),
            ids: Arc::new(FakeIds::default()),
        };
        let visits = Visits::new(visits, visits::Settings::new(school_time()));
        let connections = Arc::new(FakeConnections::new(platform.clone(), live.clone()));
        Self {
            connections,
            platform,
            ledger,
            live,
            fleet,
            clock,
            visits: Arc::new(visits),
        }
    }

    /// A wish, from its words to its end. With it, every step that asked the AI, and why its answer
    /// could not be used.
    pub async fn build(
        &self,
        wish: Wish,
        model: Arc<dyn Model>,
        name: &str,
    ) -> (Result<End, NotYet>, Vec<(String, Option<String>)>) {
        let log: Arc<dyn OperationLog> = self.ledger.clone();
        let ports = Ports {
            model,
            checks: Arc::new(CheckRunner::new(self.visits.clone()).unwrap()),
            fleet: self.fleet.clone(),
            connections: self.connections.clone(),
            workspace: self.platform.clone(),
            dialer: self.platform.clone(),
            store: self.live.clone(),
            release: self.live.clone(),
            ledger: self.ledger.clone(),
            releases: Arc::new(yours_testkit::updates::FakeReleases::default()),
            clock: self.clock.clone(),
            runner: Arc::new(Runner::new(log, Arc::new(NoHook))),
        };
        let settings = Settings {
            model: name.to_owned(),
            max_answer_tokens: 32_000,
        };
        let wish = NewWish {
            version: version(WISH),
            family: family(FAMILY),
            author: person(wish.author),
            role: wish.role,
            words: WishWords::new(wish.words).unwrap(),
            parent: AppVersion::Main,
            at: school_time(),
        };
        let end = Builder::new(ports, settings).unwrap().start(wish).await;
        let steps = self.ledger.operation(&operation(WISH)).await.unwrap();
        let steps = steps.unwrap().steps.into_iter();
        let said = steps.filter_map(|step| match step.state {
            StepState::Done(made) if made != "skipped" && step.name.contains('-') => {
                let why = made["unusable"]["why"].as_str();
                Some((step.name, why.map(str::to_owned)))
            }
            StepState::Done(_) | StepState::Waiting | StepState::Started | StepState::Undone => {
                None
            }
        });
        (end, said.collect())
    }

    /// A test world with these files, open for forms.
    async fn world(&self, changed: &[SourceFile]) -> TestWorld {
        let base = self.ledger.base(&release(RELEASE)).await.unwrap().unwrap();
        let copy = WorldCopy {
            made_for: MadeFor::Check(version(WISH)),
            app: base.point,
            serves: Serves::Shared {
                version: version(WISH),
            },
            database: base.school,
            beside: None,
        };
        let world = self.fleet.copy_world(&copy).await.unwrap();
        self.platform.write(&world.app, changed).await.unwrap();
        let its = World::Test(world.id.clone());
        let connected = self.connections.connect(&its, &world.database).await;
        connected.unwrap();
        self.live.open_gate(&its).await.unwrap();
        world
    }

    /// Plays a check once in a fresh test world with these files, as the builder does. Without files it is the app
    /// without the wish.
    pub async fn play(
        &self,
        wish: &Wish,
        files: &[SourceFile],
        check: &Check,
    ) -> Result<CheckRun, CheckError> {
        let mut row = asked(WISH);
        row.family = family(FAMILY);
        row.author = person(wish.author);
        self.ledger.save_version(&row).await.unwrap();
        let world = self.world(files).await;
        let its = World::Test(world.id.clone());
        for scene in check.scenes.as_slice() {
            let change = AccessChange::MoveTo(AppVersion::Wish(version(WISH)));
            // The runner refuses a stranger, in its own words.
            let moved = self
                .live
                .change_access(&its, &scene.person, &change, school_time());
            let _ = moved.await;
        }
        let checks = CheckRunner::new(self.visits.clone()).unwrap();
        let run = checks.run(check, Some(&family(FAMILY)), &world).await;
        let worlds = Retire::Worlds(MadeFor::Check(version(WISH)));
        self.fleet.retire(&worlds).await.unwrap();
        run
    }

    /// What people see in the version with this change: the start page, the tasks and each new page.
    pub async fn look(&self, change: &Change) -> Vec<(String, Vec<u8>)> {
        let before = app();
        let changed = changed(change);
        let world = self.world(&changed).await;
        let its = World::Test(world.id.clone());

        let new = changed
            .iter()
            .filter(|file| !before.contains_key(&file.path));
        let new = new.filter_map(|file| {
            file.path
                .as_str()
                .strip_prefix("pages/")?
                .strip_suffix(".php")
        });
        let paths: Vec<_> = ["", "assignments"].into_iter().chain(new).collect();
        let mut seen = Vec::new();
        for id in [
            "pupil-1",
            "pupil-2",
            "pupil-3",
            "pupil-4",
            "pupil-5",
            "teacher-1",
        ] {
            let who = person(id);
            let change = AccessChange::MoveTo(AppVersion::Wish(version(WISH)));
            let moved = self.live.change_access(&its, &who, &change, school_time());
            moved.await.unwrap();
            for path in &paths {
                let request = PageRequest {
                    method: Method::Get,
                    path: format!("/{path}"),
                    headers: vec![],
                    body: vec![],
                };
                let page = self
                    .visits
                    .visit(&world.app, &who, &request)
                    .await
                    .unwrap()
                    .page;
                let name = if path.is_empty() { "home" } else { path };
                seen.push((format!("{id}-{name}-{}.html", page.status), page.body));
            }
        }
        let worlds = Retire::Worlds(MadeFor::Check(version(WISH)));
        self.fleet.retire(&worlds).await.unwrap();
        seen
    }
}
