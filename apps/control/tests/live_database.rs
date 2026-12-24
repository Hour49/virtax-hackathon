//! The first start of the `live` profile, with a real Postgres for each machine that has a database.
//! Only virtax is a fake, so this says nothing about it. `live-database.sh` starts it and looks into
//! the databases afterwards.
#![allow(clippy::unwrap_used, clippy::panic)]

use control::frame::{FORM_ID, SIGN_IN, StartStep, StartSteps};
use control::shell::data::DataEndpoint;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Outside, Real, Settings};
use control::shell::site::Public;
use control::wiring::databases::{self, Databases, Streams};
use control::wiring::live::Live;
use control::wiring::system::SystemClock;
use control::wiring::{self, Parts, WiringError, live};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use yours_adapter_postgres::v1::{Postgres, Tunnel};
use yours_core::Answer;
use yours_core::formats::change::FilePath;
use yours_core::ids::{MachineId, PointId};
use yours_core::operation::{Go, Hook, Moment, NoHook, Runner, When};
use yours_core::ports::connections::Connections;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::{Gate, ReleaseState};
use yours_core::ports::platform::{Machines, Points, Which};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_fleet::machines;
use yours_testkit::build::{operation, release, update};
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_updates::copy::{self, Copier, FirstFailed, LiveMachine, MachineParts, PauseLimit};
use yours_updates::pause::OnePause;

const HOME: &str = "the first page of the app";
const FROM_SCRIPT: &str = "is not set: start this with live-database.sh";

fn setting(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} {FROM_SCRIPT}"))
}

/// Each new machine gets the next database of the script, and keeps it.
struct Containers {
    free: Mutex<Vec<u16>>,
    given: Mutex<BTreeMap<MachineId, u16>>,
}

impl Containers {
    fn port(&self, machine: &MachineId) -> Option<u16> {
        let mut given = self.given.lock().unwrap();
        if let Some(port) = given.get(machine) {
            return Some(*port);
        }
        let port = self.free.lock().unwrap().pop()?;
        given.insert(machine.clone(), port);
        Some(port)
    }

    fn used(&self) -> usize {
        self.given.lock().unwrap().len()
    }
}

impl Streams for Containers {
    fn stream<'a>(
        &'a self,
        machine: &'a MachineId,
        port: u16,
    ) -> Answer<'a, Box<dyn Tunnel>, DialError> {
        Box::pin(async move {
            assert_eq!(port, 5432);
            let not_reached = |why: String| DialError::NotReached { why };
            let port = self.port(machine);
            let port = port.ok_or_else(|| not_reached(format!("no database for {machine}")))?;
            let stream = TcpStream::connect(("127.0.0.1", port)).await;
            let stream = stream.map_err(|error| not_reached(error.to_string()))?;
            Ok(Box::new(stream) as Box<dyn Tunnel>)
        })
    }
}

/// What stays when `control` ends.
struct Server {
    settings: Settings,
    platform: Arc<FakePlatform>,
    containers: Arc<Containers>,
    /// With the live database.
    machine: OnceLock<MachineId>,
}

impl Server {
    fn new() -> Self {
        let profile = std::fs::read_to_string(setting("VX_LIVE_PROFILE")).unwrap();
        let settings = Settings::read(&profile, &|name| std::env::var_os(name)).unwrap();
        let platform = Arc::new(FakePlatform::default());
        let ports = setting("VX_LIVE_PORTS");
        // The first one in the list is taken first.
        let ports = ports.split(' ').rev().map(|port| port.parse().unwrap());
        let containers = Arc::new(Containers {
            free: Mutex::new(ports.collect()),
            given: Mutex::default(),
        });
        let server = Self {
            settings,
            platform,
            containers,
            machine: OnceLock::new(),
        };
        for image in [&server.real().app_image, &server.real().database_image] {
            let mut inside = Inside::default();
            let home = FilePath::new("pages/home.php").unwrap();
            inside.files.insert(home, HOME.as_bytes().to_vec());
            server.platform.add_image(image, Arc::new(PlainApp), inside);
        }
        server
    }

    fn real(&self) -> &Real {
        let Outside::Real(real) = &self.settings.outside else {
            panic!("live must never get the fakes")
        };
        real
    }

    async fn makes_the_database(&self) -> Result<MachineId, WiringError> {
        let streams = self.containers.clone();
        let (school, platform) = (self.settings.school, self.platform.clone());
        live::first_database(self.real(), school, platform, streams).await
    }

    async fn starts(&self, real: &Real, port: u16) -> Result<Parts, WiringError> {
        let router = wiring::visitors(&self.settings, port);
        let (platform, streams) = (self.platform.clone(), self.containers.clone());
        let steps = StartSteps::default();
        let parts = live::start(real, platform, streams, router, &steps).await?;
        let begun = steps.begun();
        let always = [StartStep::Database, StartStep::Unfinished];
        assert!(begun.starts_with(&always), "{begun:?}");
        Ok(parts)
    }

    async fn opens(&self) -> Open {
        let door = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = door.local_addr().unwrap();
        let parts = self.starts(self.real(), address.port()).await.unwrap();
        let public = Entrance {
            door: Box::new(door),
            site: Arc::new(Public::new(&self.settings.host, parts.sites)),
        };
        let data = Entrance {
            door: Box::new(TcpListener::bind("127.0.0.1:0").await.unwrap()),
            site: Arc::new(DataEndpoint::new(parts.doorman_key, parts.access)),
        };
        let shell = Shell::start(public, data, parts.work, self.settings.limits);
        Open { address, shell }
    }

    async fn machines(&self) -> Vec<MachineId> {
        let all = Machines::list(self.platform.as_ref(), &Which::AllOurs).await;
        all.unwrap().into_iter().map(|one| one.id).collect()
    }

    async fn points(&self) -> Vec<PointId> {
        let all = Points::list(self.platform.as_ref(), &Which::AllOurs).await;
        all.unwrap().into_iter().map(|one| one.id).collect()
    }
}

/// An update takes a copy of the live database, and the program ends when the point is there.
impl Server {
    async fn live(&self) -> Live {
        let databases = Databases {
            streams: self.containers.clone(),
            password: self.real().database_password.clone(),
        };
        let store = Arc::new(Postgres::on_machines(Arc::new(databases)));
        let machine = self.machine.get().unwrap();
        let connected = Connections::connect(&*store, &World::Live, machine).await;
        connected.unwrap();
        let (ledger, platform) = (&self.real().ledger_file, self.platform.clone());
        let live = Live::new(store, ledger, platform, machines::Settings::default()).await;
        live.unwrap()
    }

    async fn gate(&self) -> Gate {
        self.live().await.store.gate(&World::Live).await.unwrap()
    }

    fn copier(&self, live: &Live, hook: Arc<dyn Hook>) -> Copier {
        let platform = &self.platform;
        let databases = Databases {
            streams: self.containers.clone(),
            password: self.real().database_password.clone(),
        };
        let size = machines::Settings::default().database;
        Copier::new(copy::Parts {
            runner: Arc::new(Runner::new(live.ledger.clone(), hook)),
            ledger: live.ledger.clone(),
            release: live.store.clone(),
            pages: Arc::new(FakeGate::default()),
            points: platform.clone(),
            database: Arc::new(LiveMachine::new(MachineParts {
                ledger: live.ledger.clone(),
                machines: platform.clone(),
                points: platform.clone(),
                networks: platform.clone(),
                disks: platform.clone(),
                connections: live.store.clone(),
                clock: Arc::new(SystemClock),
            })),
            fleet: live.fleet.clone(),
            connections: live.store.clone(),
            schools: databases::schools(platform, &databases, &self.real().database_image, size),
            limit: Arc::new(NoLimit),
            one_pause: OnePause::default(),
        })
    }

    async fn leaves_a_copy(&self) {
        let live = self.live().await;
        let copier = self.copier(&live, Arc::new(EndsAtThePoint));
        let taken = copier.take(&update("update-1"), &operation("copy-1")).await;
        assert!(taken.is_err(), "{taken:?}");
    }

    /// What an update asks for before it makes the base of the new release (`run::new_app`).
    async fn makes_the_next_school(&self) -> PointId {
        let live = self.live().await;
        let copier = self.copier(&live, Arc::new(NoHook));
        let (release, operation) = (release("release-2"), operation("school-2"));
        copier.school(&release, &operation).await.unwrap()
    }
}

struct EndsAtThePoint;

impl Hook for EndsAtThePoint {
    fn at(&self, moment: &Moment<'_>) -> Go {
        match (moment.step, moment.when) {
            ("take the point", When::Recorded) => Go::Stop,
            (_, _) => Go::On,
        }
    }
}

struct NoLimit;

impl PauseLimit for NoLimit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::pending())
    }
}

/// The program while it runs, as a browser sees it.
struct Open {
    address: SocketAddr,
    shell: Shell,
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let rest = text.split_once(before);
    let found = rest.and_then(|(_, rest)| rest.split_once(after));
    found.unwrap_or_else(|| panic!("no {before:?} in {text}")).0
}

impl Open {
    fn app(&self) -> String {
        format!("app.localhost:{}", self.address.port())
    }

    async fn ask(&self, line: &str, host: &str, cookie: &str, form: &str) -> String {
        let request = format!(
            "{line} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nCookie: {cookie}\r\n\
             Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{form}",
            form.len()
        );
        let mut browser = TcpStream::connect(self.address).await.unwrap();
        browser.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        browser.read_to_string(&mut answer).await.unwrap();
        answer
    }

    /// The cookie of the session, which is in the live database from then on.
    async fn signs_in(&self) -> String {
        let page = self.ask("GET /", &self.app(), "", "").await;
        let browser = between(&page, "set-cookie: ", ";");
        let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"");
        let form = format!("{FORM_ID}={form}&person=pupil-1");
        let line = format!("POST {SIGN_IN}");
        let answer = self.ask(&line, &self.app(), browser, &form).await;
        between(&answer, "set-cookie: ", ";").to_owned()
    }

    /// Our page, and then the page of the app in its frame, from a fork of the base.
    async fn shows_the_app(&self, session: &str) {
        let page = self.ask("GET /", &self.app(), session, "").await;
        let frame = between(&page, "src=\"http://", "\"");
        let (host, path) = frame.split_once('/').unwrap();
        let entered = self.ask(&format!("GET /{path}"), host, "", "").await;
        let cookie = between(&entered, "set-cookie: ", ";");
        let page = self.ask("GET /", host, cookie, "").await;
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        assert!(page.contains(HOME), "{page}");
    }

    async fn stops(self) {
        let cut_off = self.shell.stop().await;
        assert!(cut_off.work.is_empty(), "{:?}", cut_off.work);
    }
}

fn names(parts: &Parts) -> Vec<&'static str> {
    parts.work.iter().map(|one| one.name()).collect()
}

#[tokio::test]
#[ignore = "needs the databases of live-database.sh"]
async fn the_live_profile_starts_with_its_database_in_a_machine() {
    let server = Server::new();

    let error = server.starts(server.real(), 80).await.err().unwrap();
    assert!(error.to_string().contains("first-database"), "{error}");
    assert!(server.machines().await.is_empty());

    let machine = server.makes_the_database().await.unwrap();
    server.machine.set(machine.clone()).unwrap();
    let again = server.makes_the_database().await.unwrap_err();
    let there = FirstFailed::AlreadyThere {
        machine: machine.clone(),
    };
    assert_eq!(again, WiringError::FirstDatabase(there));
    assert_eq!(server.containers.used(), 1);

    let open = server.opens().await;
    assert_eq!(server.containers.used(), 2, "the live one and the school");
    let made = server.points().await;
    assert_eq!(made.len(), 2, "a school and a base");
    assert_eq!(server.machines().await, std::slice::from_ref(&machine));
    let session = open.signs_in().await;
    open.shows_the_app(&session).await;
    open.stops().await;

    // The next start finds everything, and whoever was signed in still is.
    let open = server.opens().await;
    open.shows_the_app(&session).await;
    open.stops().await;
    assert_eq!(server.containers.used(), 2);
    assert_eq!(server.points().await, made);
    assert!(server.machines().await.contains(&machine));

    // The program ended in the middle of a copy. The next start lets people save, also if virtax can't
    // clear up yet, and goes on with that.
    server.leaves_a_copy().await;
    assert_eq!(server.gate().await, Gate::Closed);
    assert_eq!(server.points().await.len(), 3);
    for _ in 0..2 {
        let faults = &server.platform.faults;
        faults.next(PlatformCall::RemovePoint, PlatformFault::Refused);
    }
    let parts = server.starts(server.real(), 80).await.unwrap();
    assert_eq!(names(&parts), ["jobs", "recovering", "tidying"]);
    drop(parts);
    assert_eq!(server.platform.faults.left(), 0);
    assert_eq!(server.gate().await, Gate::Open);
    assert_eq!(server.points().await.len(), 3);
    let parts = server.starts(server.real(), 80).await.unwrap();
    assert_eq!(names(&parts), ["jobs", "tidying"]);
    assert_eq!(server.points().await, made);
    drop(parts);

    // An update to release 2 begins with its school. All tests of a whole update have a fake one.
    let school = server.makes_the_next_school().await;
    assert_eq!(server.containers.used(), 3);
    assert_eq!(server.points().await.len(), 3);
    assert!(server.points().await.contains(&school));

    // Somebody changed the secret but not the database.
    let mut other = server.real().clone();
    let wrong = "another-synthetic-password-0123456789";
    other.database_password = Secret::new(wrong.to_owned());
    let error = server.starts(&other, 80).await.err().unwrap();
    let error = error.to_string();
    assert!(error.contains("the live database"), "{error}");
    assert!(!error.contains(wrong), "{error}");
}
