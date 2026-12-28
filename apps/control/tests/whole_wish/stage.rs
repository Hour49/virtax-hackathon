//! The stage of `whole_update` for a wish: one release or two, the AI of the profile, and a look behind the pages.

use crate::apps::{ClassApp, source};
use crate::docker::{Container, Docker};
use crate::virtax::Virtax;
use crate::wire::Line;
use control::frame::StartSteps;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{LiveSchool, Outside, Real, Settings};
use control::shell::site::Public;
use control::updates::OwnersUpdate;
use control::wiring::alone::Alone;
use control::wiring::databases::Databases;
use control::wiring::live::{self, Live};
use control::wiring::releases::ReleaseFolder;
use control::wiring::{Parts, Ports, WiringError, mount, visitors};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use tokio::net::TcpListener;
use yours_adapter_postgres::v1::Postgres;
use yours_core::formats::release::ImageRef;
use yours_core::ids::MachineId;
use yours_core::operation::StepState;
use yours_core::ports::connections::Connections;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::serves::World;
use yours_fleet::machines;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::platform::FakePlatform;

pub fn setting(name: &str) -> String {
    let set = std::env::var(name);
    set.unwrap_or_else(|_| panic!("{name} is not set: start this with whole-wish.sh"))
}

/// What stays when `control` ends.
pub struct Server {
    pub settings: Settings,
    pub virtax: Arc<Virtax>,
    /// On which the apps ask for data.
    pub line: Arc<Line>,
    app: ClassApp,
}

/// The program itself.
pub struct Open {
    pub address: SocketAddr,
    /// Its own connection. Whoever opens the file a second time holds up its commits.
    pub ledger: Arc<dyn Ledger>,
    /// What the owner's pages work with.
    pub update: Option<Arc<OwnersUpdate>>,
    shell: Shell,
    /// The ledger is ours until then.
    alone: Alone,
}

impl Open {
    pub async fn stops(self) {
        let cut_off = self.shell.stop().await;
        drop(self.alone);
        assert!(cut_off.work.is_empty(), "{:?}", cut_off.work);
    }
}

/// In a container of this run.
fn inside(container: &Container, command: &[&str]) -> String {
    let mut docker = Command::new("docker");
    let done = docker
        .args(["exec", &container.name])
        .args(command)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{command:?}: {error}");
    String::from_utf8(done.stdout).unwrap().trim().to_owned()
}

impl Server {
    pub async fn new() -> Self {
        let profile = std::fs::read_to_string(setting("VX_WISH_PROFILE")).unwrap();
        let settings = Settings::read(&profile, &|name| std::env::var_os(name)).unwrap();
        let (run, gateway) = (setting("VX_WISH_RUN"), setting("VX_WISH_GATEWAY"));
        let docker = Docker::new(run.clone(), gateway.clone());
        let fake = Arc::new(FakePlatform::default());
        // In place of the doorman. Only containers of this run get there.
        let door = TcpListener::bind((gateway.as_str(), 9000)).await.unwrap();
        let line = Arc::<Line>::default();
        tokio::spawn(line.clone().serve(door));
        let app_of = |release: &str| ClassApp {
            image: format!("{run}:{release}"),
            docker: docker.clone(),
            scratch: PathBuf::from(setting("VX_WISH_SCRATCH")).join(release),
            line: line.clone(),
            running: Default::default(),
        };
        let app = app_of("release-1");
        let add = |image: String, app: ClassApp, guest: &str| {
            let files = Inside {
                files: source(guest),
                ..Inside::default()
            };
            fake.add_image(&ImageRef::new(image).unwrap(), Arc::new(app), files);
        };
        // guests/team-app/package, and one for each next contract.
        let guests = settings.package.iter().map(|package| {
            let app = package.parent().unwrap().file_name().unwrap();
            app.to_str().unwrap()
        });
        let guests: Vec<_> = guests.collect();
        let guest = |place: usize, class_app| guests.get(place).copied().unwrap_or(class_app);
        add(setting("VX_WISH_APP"), app.clone(), guest(0, "class-app"));
        if let Ok(next) = std::env::var("VX_WISH_NEXT_APP") {
            add(next, app_of("release-2"), guest(1, "class-app-v2"));
        }
        let database = real(&settings).database_image.clone();
        // The database itself is in the container of the machine.
        fake.add_image(&database, Arc::new(PlainApp), Inside::default());
        let virtax = Virtax {
            fake,
            docker,
            database: (database, format!("{run}:postgres")),
            databases: Default::default(),
            points: Default::default(),
        };
        Self {
            virtax: Arc::new(virtax),
            settings,
            line,
            app,
        }
    }

    pub fn real(&self) -> &Real {
        real(&self.settings)
    }

    /// `wiring::connect`, with containers in the place of virtax.
    pub async fn connects(&self, port: u16, steps: &StartSteps) -> Result<Parts, WiringError> {
        let router = visitors(&self.settings, port);
        let (platform, streams) = (self.virtax.clone(), self.virtax.clone());
        let owners = self.settings.owners.clone();
        live::start(self.real(), platform, streams, router, owners, steps).await
    }

    /// What the program `first-database` does.
    pub async fn makes_the_database(&self) -> Result<MachineId, WiringError> {
        let (platform, streams) = (self.virtax.clone(), self.virtax.clone());
        live::first_database(self.real(), LiveSchool::Test, platform, streams).await
    }

    /// As `main` puts it together.
    pub async fn opens(&self) -> Open {
        let alone = Alone::with(&self.real().ledger_file).unwrap();
        let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = door.local_addr().unwrap();
        let steps = StartSteps::default();
        let parts = self.connects(address.port(), &steps).await.unwrap();
        self.line.answers_with(parts.data_endpoint());
        let endpoint = parts.data_endpoint();
        let public = Entrance {
            door: Box::new(door),
            site: Arc::new(Public::new(&self.settings.host, parts.sites)),
        };
        let data = Entrance {
            door: Box::new(TcpListener::bind("127.0.0.1:0").await.unwrap()),
            site: Arc::new(endpoint),
        };
        Open {
            address,
            ledger: parts.ledger,
            update: parts.owners_update,
            shell: Shell::start(public, data, parts.work, self.settings.limits),
            alone,
        }
    }

    /// The one database that is there, and its answer.
    pub fn sql(&self, question: &str) -> String {
        let all = self.virtax.databases.lock().unwrap().clone();
        let live = all.values().next().unwrap();
        assert_eq!(all.len(), 1, "a copy of the database is there: {all:?}");
        inside(live, &["psql", "-U", "postgres", "-qAtc", question])
    }

    /// The files of the app in each container that runs one, with their hashes.
    pub async fn files(&self) -> Vec<BTreeMap<String, String>> {
        let running = self.app.running.lock().await.clone();
        let find = "cd /var/www/html && find lib pages public -type f | xargs sha256sum";
        let all = running.values().map(|app| {
            let said = inside(app, &["sh", "-c", find]);
            let lines = said.lines().map(|line| line.split_once("  ").unwrap());
            lines
                .map(|(hash, path)| (path.to_owned(), hash.to_owned()))
                .collect()
        });
        all.collect()
    }

    /// Why a wish doesn't go on. The program must not run any more: `control` never says it, because the reason can
    /// repeat what the AI wrote. Here the people and the answers are known, so the open step is done once more.
    pub async fn says_why(&self, machine: &MachineId) {
        let databases = Databases {
            streams: self.virtax.clone(),
            password: self.real().database_password.clone(),
        };
        let store = Arc::new(Postgres::on_machines(Arc::new(databases)));
        let connected = Connections::connect(&*store, &World::Live, machine).await;
        connected.unwrap();
        let (file, platform) = (&self.real().ledger_file, self.virtax.clone());
        let live = Live::new(store, file, platform, machines::Settings::default()).await;
        let live = live.unwrap();
        for row in live.ledger.versions().await.unwrap() {
            println!("the ledger: wish {} is {:?}", row.id, row.state);
        }
        for open in live.ledger.open_operations().await.unwrap() {
            let steps = open.steps.iter();
            let at = steps.filter(|step| step.state == StepState::Started);
            let at: Vec<_> = at.map(|step| step.name.as_str()).collect();
            println!(
                "the ledger: {} {} is open, at step {at:?}",
                open.kind, open.id
            );
        }
        let ai = self.real().ai.as_ref().map(|ai| live::ai(ai).unwrap());
        let releases = ReleaseFolder::new(self.real().releases.clone());
        let ports = Ports {
            ai,
            ..live.ports(Arc::new(releases))
        };
        let router = visitors(&self.settings, 1);
        let mounted = mount(ports, router, vec![], [0; 32]).await.unwrap();
        for wish in mounted.builder.waiting().await.unwrap() {
            // `NotYet` says the reason only in its `Debug`.
            let ended = mounted.builder.go_on(&wish).await;
            let ended = ended.map(|_| "it goes on now, so it was trouble for some time");
            println!("the builder, once more: {ended:?}");
        }
    }
}

fn real(settings: &Settings) -> &Real {
    let Outside::Real(real) = &settings.outside else {
        panic!("live must never get the fakes")
    };
    real
}
