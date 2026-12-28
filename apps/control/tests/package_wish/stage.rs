//! The app of a package (spec 10), with its pages as real PHP. `guests/team-app` is the first.

use crate::wire::{DOORMAN, Line, Php};
use control::shell::data::DataEndpoint;
use control::visits::{self, Visits};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use yours_access::Access;
use yours_checks::run::Runner as CheckRunner;
use yours_core::Answer;
use yours_core::app::{Contract, Data};
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::operation::{NoHook, Runner, StepState};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::{CommandResult, DialError, Page};
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::model::Model;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::version::WishWords;
use yours_testkit::build::{family, operation, release, version};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::guest::{GuestApp, Inside, Visit};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_wishes::build::{Builder, End, NewWish, NotYet, Package, Ports, Settings};
use yours_wishes::change::apply;

const RELEASE: &str = "release-1";
const WISH: &str = "package-wish";
/// `about.md` of the team app names another one in its example.
pub const FAMILY: &str = "d4b1";
/// The folders of the app that a change can reach.
const FOLDERS: [&str; 3] = ["lib", "pages", "public"];

pub type Files = BTreeMap<FilePath, Vec<u8>>;

/// The folder of the app, and its package read.
pub struct Folder {
    app: PathBuf,
    contract: Arc<Contract>,
    data: Data,
    pub package: Package,
}

impl Folder {
    pub fn read() -> Self {
        let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests/team-app");
        let text = |name: &str| std::fs::read_to_string(app.join("package").join(name)).unwrap();
        let texts = ["contract.json", "data.json", "names.json"].map(text);
        let contract = Contract::read(&texts[0]).unwrap();
        let data = Data::read(&texts[1], &contract).unwrap();
        let package = Package::new(text("about.md"), texts, &contract, &data);
        Self {
            contract: Arc::new(contract),
            data,
            package,
            app,
        }
    }

    /// A file beside the package, such as a wish that we wrote by hand.
    pub fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.app.join(name)).unwrap()
    }

    fn files(&self) -> Files {
        files_in(&self.app)
    }

    /// Every file that the change touches, as it is after it.
    pub fn changed(&self, change: &Change) -> Vec<SourceFile> {
        let files = self.files().into_iter();
        let files = files.map(|(path, content)| SourceFile { path, content });
        apply(&files.collect::<Vec<_>>(), change.as_slice()).unwrap()
    }
}

/// All that a change can reach in the folder of an app.
pub fn files_in(app: &Path) -> Files {
    let mut files = Files::new();
    for folder in FOLDERS {
        for entry in std::fs::read_dir(app.join(folder)).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            let path = FilePath::new(format!("{folder}/{name}")).unwrap();
            files.insert(path, std::fs::read(entry.path()).unwrap());
        }
    }
    files
}

/// The app in one container, which is every fake machine in turn, as in `tests/first_wish`.
struct Container {
    name: String,
    php: Php,
    /// How often it got files, and the ones that it has.
    has: Mutex<(u64, Files)>,
}

impl Container {
    /// The one that `package-wish.sh` has started. It asks this endpoint for data.
    fn of_the_script(endpoint: DataEndpoint) -> Self {
        let host = std::env::var("CLASS_APP_HOST").unwrap();
        Self {
            name: std::env::var("CLASS_APP_NAME").unwrap(),
            php: Php {
                // The tests are a few in one program.
                host: host.leak(),
                line: Line::to(endpoint),
            },
            has: Mutex::default(),
        }
    }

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
    pub author: String,
    pub words: String,
}

pub struct Stage {
    folder: Folder,
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    fleet: Arc<FakeFleet>,
    connections: Arc<FakeConnections>,
    clock: Arc<FakeClock>,
    visits: Arc<Visits>,
}

impl Stage {
    pub async fn new(folder: Folder) -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let live = FakeLive::default();
        let contract = folder.contract.clone();
        live.add_app(World::Live, contract, &folder.data, release(RELEASE));
        let live = Arc::new(live);
        let now = folder.data.now;
        let clock = Arc::new(FakeClock::new(now));
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
        let fleet = Arc::new(fleet.with_live(live.clone()));
        let access = Access::new(
            Secret::new([3; 32]),
            clock.clone(),
            ledger.clone(),
            live.clone(),
            vec![],
        );
        let access = Arc::new(access.with_app(live.clone()));
        let endpoint = DataEndpoint::new(Secret::new(DOORMAN.to_owned()), access.clone());
        let endpoint = endpoint.with_app(Some(folder.contract.clone().into()));
        let image = format!("team-app@sha256:{}", "a".repeat(64));
        let reference = ImageRef::new(image).unwrap();
        let source = AppSource::Image { reference };
        let inside = Inside {
            files: folder.files(),
            ..Inside::default()
        };
        let container = Arc::new(Container::of_the_script(endpoint));
        fleet.add_app(&source, container, inside).unwrap();
        // Nobody has used the app yet, so this is the data of the package.
        let school = fleet.capture_database().await.unwrap();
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
        let visits = Visits::new(visits, visits::Settings::new(now));
        let connections = Arc::new(FakeConnections::new(platform.clone(), live.clone()));
        Self {
            folder,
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
        let package = self.folder.package.clone();
        let people = package.people.iter().map(|one| one.id.clone());
        let checks = CheckRunner::of([package.names.as_str()], people, self.visits.clone());
        let ports = Ports {
            model,
            checks: Arc::new(checks.unwrap()),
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
        let author = package.people.iter();
        let author = { author }.find(|one| one.id.as_str() == wish.author);
        let author = author.unwrap_or_else(|| panic!("nobody is {}", wish.author));
        let wish = NewWish {
            version: version(WISH),
            family: family(FAMILY),
            author: author.id.clone(),
            role: author.role,
            words: WishWords::new(wish.words).unwrap(),
            parent: AppVersion::Main,
            at: self.folder.data.now,
        };
        let builder = Builder::for_package(ports, settings, package, vec![]).unwrap();
        let end = builder.start(wish).await;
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

    pub fn folder(&self) -> &Folder {
        &self.folder
    }
}
