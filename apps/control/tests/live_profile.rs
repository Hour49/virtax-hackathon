//! The `live` profile, as far as it goes without virtax and without a database: the fleet's regular
//! work, and what stops the start. tests/load-school.sh has the part with a real Postgres.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use control::shell::settings::{
    DATABASE_URL, DOORMAN_KEY, Outside, Real, Restarts, Settings, VIRTAX_KEY,
};
use control::shell::work::{Background, WorkState};
use control::wiring::tidying::Tidying;
use control::wiring::{WiringError, live};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::PointId;
use yours_core::operation::{NoHook, Operation, OperationState};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::platform::{Disks, Machines, Networks, Points, Tag, Which};
use yours_core::version::Base;
use yours_fleet::machines::{self, MachineFleet};
use yours_fleet::recover::Recovery;
use yours_testkit::build::{operation, release, school_time};
use yours_testkit::connections::FakeConnections;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_updates::copy::{LiveMachine, MachineParts};

const RESTARTS: Restarts = Restarts {
    most: 5,
    within: Duration::from_secs(60),
};

fn image(digit: &str) -> ImageRef {
    ImageRef::new(format!("class-app@sha256:{}", digit.repeat(64))).unwrap()
}

/// What stays when `control` ends: virtax and the ledger. Each fleet on it is a new start.
struct Server {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    ids: Arc<FakeIds>,
}

impl Server {
    fn new() -> Self {
        let platform = Arc::new(FakePlatform::default());
        platform.add_image(&image("a"), Arc::new(PlainApp), Inside::default());
        Self {
            platform,
            ledger: Arc::default(),
            ids: Arc::default(),
        }
    }

    fn fleet(&self) -> Arc<MachineFleet> {
        let outside = machines::Outside {
            machines: self.platform.clone(),
            points: self.platform.clone(),
            networks: self.platform.clone(),
            disks: self.platform.clone(),
            capacity: self.platform.clone(),
            dialer: self.platform.clone(),
            workspace: self.platform.clone(),
            ledger: self.ledger.clone(),
            clock: Arc::new(FakeClock::new(school_time())),
            ids: self.ids.clone(),
            hook: Arc::new(NoHook),
        };
        Arc::new(MachineFleet::new(outside, machines::Settings::default()))
    }

    /// The ledger has no live database, as before the first one is made.
    fn tidying(&self) -> Tidying {
        let live = FakeLive::new(School::invented(), release("release-1"));
        let live = LiveMachine::new(MachineParts {
            ledger: self.ledger.clone(),
            machines: self.platform.clone(),
            points: self.platform.clone(),
            networks: self.platform.clone(),
            disks: self.platform.clone(),
            connections: Arc::new(FakeConnections::new(self.platform.clone(), Arc::new(live))),
            clock: Arc::new(FakeClock::new(school_time())),
        });
        Tidying(Recovery::new((*self.fleet()).clone(), Arc::new(live)))
    }

    async fn school(&self) -> PointId {
        let platform = self.platform.as_ref();
        let tag = |step| Tag {
            operation: operation("school"),
            step,
        };
        let size = machines::Settings::default().app;
        let network = Networks::create(platform, &tag(0)).await.unwrap();
        let machine = Machines::create(platform, &image("a"), size, &network, &tag(1)).await;
        let machine = machine.unwrap();
        platform.arrived(&machine).await.unwrap();
        let point = platform.capture(&machine, &tag(2)).await.unwrap();
        platform.ready(&point).await.unwrap();
        let disk = platform.disk(&machine).unwrap();
        Machines::remove(platform, &machine).await.unwrap();
        Disks::remove(platform, &disk).await.unwrap();
        Networks::remove(platform, &network).await.unwrap();
        point
    }

    /// A machine for building. This run ended in the middle, so nobody gave the lease back.
    async fn leaves_a_workspace(&self) {
        let reference = image("a");
        let (fleet, school) = (self.fleet(), self.school().await);
        let app = AppSource::Image { reference };
        let base = fleet.build_base(&release("release-1"), &app, &school).await;
        std::mem::forget(fleet.workspace(&base.unwrap()).await.unwrap());
        assert_eq!(self.machines().await, 1);
    }

    async fn machines(&self) -> usize {
        let all = Machines::list(self.platform.as_ref(), &Which::AllOurs).await;
        all.unwrap().len()
    }
}

#[tokio::test(start_paused = true)]
async fn the_first_tidying_is_at_start_and_removes_what_an_earlier_run_left() {
    let server = Server::new();
    server.leaves_a_workspace().await;
    let work = Background::start(vec![Arc::new(server.tidying())], RESTARTS);
    sleep(Tidying::EVERY / 2).await;
    assert_eq!(server.machines().await, 0);
    assert!(work.stop(Duration::from_secs(1)).await.is_empty());
}

/// A crash can lose the ledger's word for something, and then only the comparison finds it.
#[tokio::test(start_paused = true)]
async fn tidying_removes_what_the_ledger_does_not_explain() {
    let server = Server::new();
    let fork = Operation {
        id: operation("undone"),
        kind: "fleet/fork".to_owned(),
        input: serde_json::Value::Null,
        steps: vec![],
        state: OperationState::Undone,
    };
    server.ledger.add_operation(&fork).await.unwrap();
    let tag = Tag {
        operation: fork.id,
        step: 0,
    };
    let platform = server.platform.as_ref();
    Networks::create(platform, &tag).await.unwrap();
    let work = Background::start(vec![Arc::new(server.tidying())], RESTARTS);
    sleep(Tidying::EVERY / 2).await;
    let left = Networks::list(platform, &Which::AllOurs).await.unwrap();
    assert_eq!(left, []);
    assert!(work.stop(Duration::from_secs(1)).await.is_empty());
}

/// Otherwise they would remove each other's machines.
#[tokio::test]
async fn two_ledgers_never_share_a_mark() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let mut marks = Vec::new();
    for file in ["mark-one.sqlite", "mark-other.sqlite", "mark-one.sqlite"] {
        let mut real = real();
        real.ledger_file = folder.join(file);
        marks.push(live::marked(&real).await.unwrap().mark);
    }
    assert!(marks[0].starts_with(&real().virtax.mark));
    assert_eq!(marks[0], marks[2]);
    assert_ne!(marks[0], marks[1]);
}

/// virtax can be away for longer than the restarts of failed work last.
#[tokio::test(start_paused = true)]
async fn tidying_goes_on_after_any_number_of_failures() {
    let server = Server::new();
    server.leaves_a_workspace().await;
    for _ in 0..20 {
        let faults = &server.platform.faults;
        faults.next(PlatformCall::RemoveMachine, PlatformFault::Refused);
    }
    let work = Background::start(vec![Arc::new(server.tidying())], RESTARTS);
    sleep(Tidying::EVERY / 2).await;
    assert_eq!(server.machines().await, 1);
    sleep(Tidying::EVERY * 21).await;
    assert_eq!(server.platform.faults.left(), 0);
    assert_eq!(server.machines().await, 0);
    assert_eq!(work.states(), [("tidying", WorkState::Running)]);
    assert!(work.stop(Duration::from_secs(1)).await.is_empty());
}

fn real() -> Real {
    let secrets = |name: &str| {
        let value = match name {
            DOORMAN_KEY => "synthetic-doorman-key-for-tests-0001",
            DATABASE_URL => "postgres://control:hunter2@127.0.0.1:1/live",
            VIRTAX_KEY => "hunter2",
            _ => return None,
        };
        Some(value.into())
    };
    let settings = Settings::read(include_str!("../profiles/live.json"), &secrets).unwrap();
    let Outside::Real(mut real) = settings.outside else {
        panic!("live must never get the fakes")
    };
    // Nothing listens on this address of our own computer.
    real.virtax.api = "127.0.0.2".to_owned();
    real.release = release("release-1");
    real.app_image = image("a");
    *real
}

#[tokio::test(start_paused = true)]
async fn a_virtax_that_is_not_there_stops_the_start() {
    let error = live::virtax(&real().virtax).await.err();
    let Some(WiringError::NotConnected { part, why }) = error else {
        panic!("{error:?}")
    };
    assert_eq!(part, "virtax");
    assert!(!why.contains("hunter2"), "{why}");
}

fn base(app: &str) -> Base {
    let point = |id: &str| PointId::new(id).unwrap();
    Base {
        release: release("release-1"),
        app: AppSource::Image {
            reference: image(app),
        },
        point: point("base"),
        school: point("school"),
    }
}

async fn stops(ledger: &FakeLedger) -> WiringError {
    let live = FakeLive::new(School::invented(), release("release-1"));
    let complete = live::is_complete(&real(), ledger, &live).await;
    complete.unwrap_err()
}

/// Until they are there, each piece is named, and nothing stands in for it.
#[tokio::test(start_paused = true)]
async fn live_without_a_piece_does_not_start_and_names_all_that_are_missing() {
    let ledger = FakeLedger::default();
    let error = stops(&ledger).await.to_string();
    for piece in ["the base of release-1", "SchoolMaker", "#35"] {
        assert!(error.contains(piece), "{piece} is not in: {error}");
    }
    ledger.save_base(&base("a")).await.unwrap();
    let error = stops(&ledger).await.to_string();
    assert!(!error.contains("base") && error.contains("#35"), "{error}");
}

#[tokio::test(start_paused = true)]
async fn a_base_from_another_image_than_the_one_in_the_settings_stops_the_start() {
    let ledger = FakeLedger::default();
    ledger.save_base(&base("b")).await.unwrap();
    let release = release("release-1");
    assert_eq!(stops(&ledger).await, WiringError::OtherApp { release });
}
