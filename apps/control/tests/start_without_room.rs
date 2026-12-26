//! `control` is started again while a switch can't go back, because the test world of a wish has the room of the live
//! database. The start, the switch, the way back and the fleet are the real ones, on one ledger file. Only virtax and the
//! live database are fakes, and after the first program no database answers at all: whether the start finds the room is
//! decided before anybody asks one.
#![allow(clippy::unwrap_used, clippy::panic)]

use control::frame::StartSteps;
use control::router;
use control::shell::settings::{
    DATABASE_PASSWORD, DOORMAN_KEY, Outside, Real, Settings, VIRTAX_KEY,
};
use control::wiring::WiringError;
use control::wiring::databases::{Databases, Streams};
use control::wiring::live::{self, Live};
use std::pin::Pin;
use std::sync::Arc;
use tempfile::TempDir;
use yours_adapter_postgres::v1::{Postgres, Tunnel};
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{MachineId, PointId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{Go, Hook, Moment, When};
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, Retire, WorldCopy};
use yours_core::ports::guest::DialError;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::{Disks, Machines, Networks, Phase, Points, Size, Tag, Which};
use yours_core::ports::updates::{OpenYeses, YesNotWritten};
use yours_core::serves::{Serves, World};
use yours_core::version::{UpdateRecord, UpdateState};
use yours_fleet::machines::{self, MachineFleet};
use yours_testkit::build::{main_app, operation, release, school_time, update, version};
use yours_testkit::connections::FakeConnections;
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault, Server};
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_updates::copy::{LiveMachine, MachineParts, PauseLimit};
use yours_updates::pause::OnePause;
use yours_updates::plan::{Versions, new_update};
use yours_updates::switch::{self, Ended, Order, Switcher};

/// The system and the live database take 512 MiB each, and the new main app 256, so 512 are free. The test world of a
/// wish takes 768: it fits only while the live database has no machine.
const SERVER: u64 = 1792 << 20;

const SWITCH: &str = "the-switch";

struct NoDatabase;

impl Streams for NoDatabase {
    fn stream<'a>(&'a self, _: &'a MachineId, _: u16) -> Answer<'a, Box<dyn Tunnel>, DialError> {
        let why = "there is no Postgres in this test".to_owned();
        Box::pin(async move { Err(DialError::NotReached { why }) })
    }
}

struct NobodySaysYes;

impl OpenYeses for NobodySaysYes {
    fn write_down(&self) -> Answer<'_, (), YesNotWritten> {
        Box::pin(async { Ok(()) })
    }
}

struct NoLimit;

impl PauseLimit for NoLimit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::pending())
    }
}

/// What stays when the program ends.
struct Stage {
    real: Real,
    platform: Arc<FakePlatform>,
    /// What the test of a wish starts.
    wish: WorldCopy,
    _folder: TempDir,
}

fn tag(id: &str) -> Tag {
    let operation = operation(id);
    Tag { operation, step: 0 }
}

fn image(letter: &str) -> ImageRef {
    ImageRef::new(format!("class-app@sha256:{}", letter.repeat(64))).unwrap()
}

fn real(folder: &TempDir) -> Real {
    let secrets = |name: &str| {
        let value = match name {
            DOORMAN_KEY => "synthetic-doorman-key-for-tests-0001",
            DATABASE_PASSWORD => "synthetic-database-password-hunter2-01",
            VIRTAX_KEY => "hunter2",
            _ => return None,
        };
        Some(value.into())
    };
    let settings = Settings::read(include_str!("../profiles/live.json"), &secrets).unwrap();
    let Outside::Real(mut real) = settings.outside else {
        panic!("live must never get the fakes")
    };
    real.ledger_file = folder.path().join("ledger.sqlite");
    real.releases = folder.path().join("releases");
    real.app_image = image("a");
    *real
}

async fn start(platform: &FakePlatform, image: &ImageRef, size: Size, id: &str) -> MachineRecord {
    let tag = tag(id);
    let network = Networks::create(platform, &tag).await.unwrap();
    let id = Machines::create(platform, image, size, &network, &tag);
    let id = id.await.unwrap();
    platform.arrived(&id).await.unwrap();
    MachineRecord {
        disk: platform.disk(&id).unwrap(),
        id,
        world: World::Live,
        purpose: Purpose::Database,
        state: MachineState::Running,
        operation: tag.operation,
        network,
        last_used: school_time(),
        sleeps: 0,
    }
}

/// Its machine is gone, so it takes no room.
async fn clean_point(platform: &FakePlatform, image: &ImageRef, size: Size, id: &str) -> PointId {
    let made_from = start(platform, image, size, id).await;
    let point = platform.capture(&made_from.id, &tag(id)).await.unwrap();
    platform.ready(&point).await.unwrap();
    let removed = Machines::remove(platform, &made_from.id).await;
    removed.unwrap();
    let removed = Disks::remove(platform, &made_from.disk).await;
    removed.unwrap();
    let removed = Networks::remove(platform, &made_from.network).await;
    removed.unwrap();
    point
}

impl Stage {
    fn databases(&self) -> Databases {
        Databases {
            streams: Arc::new(NoDatabase),
            password: self.real.database_password.clone(),
        }
    }

    /// The ledger and the fleet of one program.
    async fn program(&self) -> Live {
        let store = Arc::new(Postgres::on_machines(Arc::new(self.databases())));
        let (file, platform) = (&self.real.ledger_file, self.platform.clone());
        let live = Live::new(store, file, platform, machines::Settings::default());
        live.await.unwrap()
    }

    /// An update could not switch, and is on its way back: the old machine of the live database is gone, and virtax has
    /// not started the new one yet. All pages are held.
    async fn on_the_way_back() -> Self {
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let real = real(&folder);
        std::fs::create_dir(&real.releases).unwrap();
        let platform = Arc::new(FakePlatform::default());
        for image in [&real.app_image, &real.database_image, &image("b")] {
            platform.add_image(image, Arc::new(PlainApp), Inside::default());
        }
        let (postgres, size) = (&real.database_image, machines::Settings::default().database);
        let school = clean_point(&platform, postgres, size, "the-school").await;
        let old = start(&platform, postgres, size, "the-first-start").await;
        let mut stage = Self {
            wish: WorldCopy {
                made_for: MadeFor::Check(version("steps")),
                app: school.clone(),
                serves: Serves::Shared {
                    version: version("steps"),
                },
                database: school.clone(),
                beside: None,
            },
            real,
            platform,
            _folder: folder,
        };
        let live = stage.program().await;
        live.ledger.save_machine(&old).await.unwrap();
        let reference = image("b");
        let app = AppSource::Image { reference };
        let new = release("release-2");
        let base = live.fleet.build_base(&new, &app, &school).await;
        stage.wish.app = base.unwrap();
        // It runs already, so nothing that is planned below meets it.
        let new_app = main_app("release-2");
        let new_app = live.fleet.lease(&World::Live, &new_app).await;
        new_app.unwrap().finish();
        stage.platform.set_server(Server {
            total_bytes: SERVER,
            ..Server::default()
        });
        stage.switches(&live, &old).await;
        stage
    }

    async fn switches(&self, live: &Live, old: &MachineRecord) {
        let ready = UpdateRecord {
            state: UpdateState::Ready,
            ..new_update(
                update("update-1"),
                release("release-1"),
                release("release-2"),
            )
        };
        live.ledger.save_update(&ready).await.unwrap();
        let school = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let connections = FakeConnections::new(self.platform.clone(), school.clone());
        connections.starts_with(World::Live, old.id.clone());
        let database = LiveMachine::new(MachineParts {
            ledger: live.ledger.clone(),
            machines: self.platform.clone(),
            points: self.platform.clone(),
            networks: self.platform.clone(),
            disks: self.platform.clone(),
            connections: Arc::new(connections),
            clock: Arc::new(FakeClock::new(school_time())),
        });
        let switcher = Switcher::new(switch::Parts {
            runner: live.runner.clone(),
            ledger: live.ledger.clone(),
            live: school.clone(),
            release: school.clone(),
            pages: Arc::new(FakeGate::default()),
            points: self.platform.clone(),
            database: Arc::new(database),
            fleet: live.fleet.clone(),
            yeses: Arc::new(NobodySaysYes),
            limit: Arc::new(NoLimit),
            one_pause: OnePause::default(),
        });
        school.faults.next(LiveCall::Migrate, LiveFault::Fails);
        // The way back is tried twice at once.
        for _ in 0..2 {
            let not_now = PlatformFault::NotNow;
            self.platform.faults.next(PlatformCall::Fork, not_now);
        }
        let order = Order {
            update: update("update-1"),
            operation: operation(SWITCH),
            versions: Versions::new([].into()).unwrap(),
            migrations: vec![],
        };
        let ended = switcher.switch(&order).await.unwrap();
        assert!(matches!(ended, Ended::NotOver { .. }), "{ended:?}");
        assert!(!self.has_the_live_database().await);
    }

    /// Did the way back get a machine for the live database?
    async fn has_the_live_database(&self) -> bool {
        let all = Machines::list(self.platform.as_ref(), &Which::AllOurs).await;
        let mut made_by = all.unwrap().into_iter().filter_map(|one| one.tag);
        made_by.any(|tag| tag.operation == operation(SWITCH))
    }

    /// Somebody starts `control` again. It can't get through without a Postgres, but it can come to the machine.
    async fn starts(&self) -> bool {
        let router = router::Settings::new("http", "classapp.localhost:8080");
        let (platform, streams) = (self.platform.clone(), Arc::new(NoDatabase));
        let steps = StartSteps::default();
        let started = live::start(&self.real, platform, streams, router, vec![], &steps).await;
        // It ends there and not earlier, for example at a setting.
        let error = started.err().unwrap();
        let WiringError::NotConnected { part, .. } = &error else {
            panic!("{error}")
        };
        assert!(part.starts_with("the live database"), "{error}");
        self.has_the_live_database().await
    }
}

/// The same without a wish: the next start gives the live database its room again.
#[tokio::test]
async fn a_start_ends_a_way_back() {
    let stage = Stage::on_the_way_back().await;
    assert!(stage.starts().await);
}

/// Everybody is locked out, so somebody starts `control` again. Whatever would remove the test world of the wish begins
/// only when the start is over, and the start is never over without the live database.
#[tokio::test]
async fn a_start_ends_a_way_back_although_a_wish_was_tested() {
    let stage = Stage::on_the_way_back().await;
    let world = stage.program().await.fleet.copy_world(&stage.wish).await;
    world.unwrap();
    let mut starts = vec![];
    for _ in 0..3 {
        starts.push(stage.starts().await);
    }
    let worlds = Retire::Worlds(stage.wish.made_for.clone());
    let removed = stage.program().await.fleet.retire(&worlds).await;
    removed.unwrap();
    let after = stage.starts().await;
    assert_eq!(
        starts, [true; 3],
        "three starts, and the live database never had room. When the world was removed by hand, it had: {after}"
    );
}

/// The program ends when this step is done.
struct EndsAfter(&'static str);

impl Hook for EndsAfter {
    fn at(&self, moment: &Moment<'_>) -> Go {
        match (moment.step == self.0, moment.when) {
            (true, When::Recorded) => Go::Stop,
            _ => Go::On,
        }
    }
}

impl Stage {
    /// The program ends while its fleet makes the test world of the wish. Both machines run, and no row names them.
    async fn ends_in_the_middle_of_a_test_world(&self) {
        let (ledger, platform) = (self.program().await.ledger, self.platform.clone());
        let outside = machines::Outside {
            machines: platform.clone(),
            points: platform.clone(),
            networks: platform.clone(),
            disks: platform.clone(),
            capacity: platform.clone(),
            dialer: platform.clone(),
            workspace: platform,
            ledger: ledger.clone(),
            clock: Arc::new(FakeClock::new(school_time())),
            ids: Arc::new(FakeIds::default()),
            hook: Arc::new(EndsAfter("app-arrived")),
        };
        let fleet = MachineFleet::new(outside, machines::Settings::default());
        assert!(fleet.copy_world(&self.wish).await.is_err());
        let rows = ledger.machines().await.unwrap();
        assert!(rows.iter().all(|row| row.world == World::Live), "{rows:?}");
    }

    /// Nobody knows yet if the main app will run again.
    async fn has_an_app_that_is_still_starting(&self) {
        let ledger = self.program().await.ledger;
        let mut rows = ledger.machines().await.unwrap().into_iter();
        let is_app = |row: &MachineRecord| matches!(row.purpose, Purpose::App(_));
        let app = rows.find(is_app).unwrap();
        self.platform.never_sleeps(&app.id).unwrap();
        assert!(self.platform.sleep(&app.id).await.is_err());
        assert_eq!(self.platform.phase(&app.id).await, Ok(Phase::Moving));
        let state = MachineState::Unknown;
        let row = MachineRecord { state, ..app };
        ledger.save_machine(&row).await.unwrap();
    }

    /// The new machine of the live database ends, and virtax doesn't have it any more.
    async fn loses_the_live_database(&self) {
        let all = Machines::list(self.platform.as_ref(), &Which::AllOurs).await;
        for one in all.unwrap() {
            if one
                .tag
                .is_some_and(|tag| tag.operation == operation(SWITCH))
            {
                let removed = Machines::remove(self.platform.as_ref(), &one.id).await;
                removed.unwrap();
            }
        }
        assert!(!self.has_the_live_database().await);
    }
}

/// Only the fleet's tidying finds these machines, and that begins when the start is over too.
#[tokio::test]
async fn a_start_ends_a_way_back_although_a_test_world_is_half_made() {
    let stage = Stage::on_the_way_back().await;
    stage.ends_in_the_middle_of_a_test_world().await;
    assert!(stage.starts().await);
}

/// The live database only needs the room of the others.
#[tokio::test]
async fn a_start_ends_a_way_back_although_one_machine_can_not_be_tidied() {
    let stage = Stage::on_the_way_back().await;
    stage.ends_in_the_middle_of_a_test_world().await;
    stage.has_an_app_that_is_still_starting().await;
    assert!(stage.starts().await);
    let tidied = stage.program().await.fleet.tidy().await;
    assert_eq!(tidied, Err(FleetError::StillStarting));
}

/// The ledger says that it runs, but nobody was connected to it yet.
#[tokio::test]
async fn a_start_ends_a_way_back_that_has_lost_its_new_machine() {
    let stage = Stage::on_the_way_back().await;
    assert!(stage.starts().await);
    stage.loses_the_live_database().await;
    assert!(stage.starts().await);
}
