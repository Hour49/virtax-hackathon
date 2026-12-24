//! The `live` profile, as far as it goes without virtax and without a database: the fleet's regular
//! work, what an earlier run left in the middle, and what the first start makes. live_database.rs has
//! the part with a real Postgres.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use control::frame::{StartStep, StartSteps};
use control::shell::settings::{
    DATABASE_PASSWORD, DOORMAN_KEY, Outside, Real, Restarts, Settings, VIRTAX_KEY,
};
use control::shell::work::{Background, WorkState};
use control::wiring::missing::NotBuilt;
use control::wiring::recovering::Recovering;
use control::wiring::tidying::Tidying;
use control::wiring::{WiringError, live};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{MachineId, PointId, ReleaseId};
use yours_core::operation::{
    Go, Hook, Moment, NoHook, Operation, OperationState, Runner, StepError,
};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{Gate, ReleaseState};
use yours_core::ports::platform::{Disks, Machines, Networks, Points, Tag, Which};
use yours_core::serves::World;
use yours_core::version::Base;
use yours_fleet::machines::{self, MachineFleet};
use yours_fleet::recover::Recovery;
use yours_testkit::answers::FakeChecks;
use yours_testkit::build::{operation, release, school_time, update};
use yours_testkit::connections::FakeConnections;
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::FakeOpenYeses;
use yours_updates::copy::{
    self, Copier, LiveMachine, MachineParts, PauseLimit, SchoolFiller, SchoolMachine, SchoolParts,
};
use yours_updates::pause::OnePause;
use yours_updates::run::{self, NotBegun, Updates};
use yours_updates::switch::{self, Switcher};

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

/// Everything that `control` puts together at its start, on the fakes.
struct Program {
    live: Arc<FakeLive>,
    copier: Arc<Copier>,
    fleet: Arc<MachineFleet>,
    recovering: Recovering,
    updates: Arc<Updates>,
}

/// The school is in every machine.
struct Filled;

impl SchoolFiller for Filled {
    fn fill<'a>(&'a self, _: &'a MachineId, _: &'a ReleaseId) -> Answer<'a, (), StepError> {
        Box::pin(async { Ok(()) })
    }
}

struct NoLimit;

impl PauseLimit for NoLimit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::pending())
    }
}

impl Server {
    /// As in the live profile: the sides that nobody has built are missing.
    fn updates(
        &self,
        live: &Arc<FakeLive>,
        fleet: Arc<MachineFleet>,
        copier: Arc<Copier>,
        switcher: Arc<Switcher>,
    ) -> Arc<Updates> {
        let missing = Arc::new(NotBuilt);
        Arc::new(Updates::new(run::Parts {
            ledger: self.ledger.clone(),
            live: live.clone(),
            release: live.clone(),
            fleet,
            releases: missing.clone(),
            build: missing.clone(),
            checks: Arc::new(FakeChecks::new(|_, _, _| panic!("no check runs"))),
            four_way: missing.clone(),
            records: missing.clone(),
            old_with_new: missing,
            copier,
            switcher,
            clock: Arc::new(FakeClock::new(school_time())),
            ids: Arc::new(FakeIds::default()),
            known_pages: BTreeSet::new(),
        }))
    }

    async fn program(&self, live: &Arc<FakeLive>, hook: Arc<dyn Hook>) -> Program {
        let fleet = self.fleet();
        let database = FakeDatabase::start(self.platform.clone(), live.clone()).await;
        let database = Arc::new(database.unwrap());
        let connections = FakeConnections::new(self.platform.clone(), live.clone());
        let runner = Arc::new(Runner::new(self.ledger.clone(), hook));
        let one_pause = OnePause::default();
        let pages = Arc::new(FakeGate::default());
        let schools = SchoolMachine::new(SchoolParts {
            machines: self.platform.clone(),
            networks: self.platform.clone(),
            disks: self.platform.clone(),
            filler: Arc::new(Filled),
            image: image("a"),
            size: machines::Settings::default().database,
        });
        let copier = Arc::new(Copier::new(copy::Parts {
            runner: runner.clone(),
            ledger: self.ledger.clone(),
            release: live.clone(),
            pages: pages.clone(),
            points: self.platform.clone(),
            database: database.clone(),
            fleet: fleet.clone(),
            connections: Arc::new(connections),
            schools: Arc::new(schools),
            limit: Arc::new(NoLimit),
            one_pause: one_pause.clone(),
        }));
        let switcher = Arc::new(Switcher::new(switch::Parts {
            runner,
            ledger: self.ledger.clone(),
            live: live.clone(),
            release: live.clone(),
            pages,
            points: self.platform.clone(),
            database,
            fleet: fleet.clone(),
            yeses: Arc::new(FakeOpenYeses::new(live.clone(), self.ledger.clone())),
            limit: Arc::new(NoLimit),
            one_pause,
        }));
        let updates = self.updates(live, fleet.clone(), copier.clone(), switcher);
        let recovering = Recovering(updates.clone());
        let live = live.clone();
        Program {
            live,
            copier,
            fleet,
            recovering,
            updates,
        }
    }

    /// The steps that the page of a start would show.
    async fn starts(&self, live: &Arc<FakeLive>) -> Result<Vec<StartStep>, WiringError> {
        let steps = StartSteps::default();
        let program = self.program(live, Arc::new(NoHook)).await;
        assert!(program.recovering.pass().await);
        let (ledger, fleet) = (self.ledger.as_ref(), program.fleet.as_ref());
        live::complete(
            &real(),
            ledger,
            program.live.as_ref(),
            &program.copier,
            fleet,
            &steps,
        )
        .await?;
        Ok(steps.begun())
    }

    async fn points(&self) -> usize {
        let all = Points::list(self.platform.as_ref(), &Which::AllOurs).await;
        all.unwrap().len()
    }
}

fn live_on(name: &str) -> Arc<FakeLive> {
    Arc::new(FakeLive::new(School::invented(), release(name)))
}

#[tokio::test(start_paused = true)]
async fn the_first_start_makes_the_school_and_the_base_and_the_next_one_finds_them() {
    let (server, live) = (Server::new(), live_on("release-1"));
    server.starts(&live).await.unwrap();
    let made = server.ledger.base(&release("release-1")).await.unwrap();
    let made = made.unwrap();
    assert_eq!(server.platform.ready(&made.school).await, Ok(()));
    assert_eq!(server.points().await, 2, "a school and a base");
    server.starts(&live).await.unwrap();
    let now = server.ledger.base(&release("release-1")).await.unwrap();
    assert_eq!(now, Some(made));
    assert_eq!(server.points().await, 2);
}

/// Whoever waits sees which of the two it is. A start that finds them must not name them.
#[tokio::test(start_paused = true)]
async fn the_school_and_the_app_are_steps_only_when_they_are_made() {
    let (server, live) = (Server::new(), live_on("release-1"));
    let first = server.starts(&live).await.unwrap();
    assert_eq!(first, [StartStep::School, StartStep::App]);
    let next = server.starts(&live).await.unwrap();
    assert_eq!(next, []);
}

/// Each piece that can't be made ends the start, and the next start tries again.
#[tokio::test(start_paused = true)]
async fn a_base_that_cannot_be_made_stops_the_start_and_the_next_one_makes_it() {
    let (server, live) = (Server::new(), live_on("release-1"));
    for _ in 0..2 {
        let faults = &server.platform.faults;
        faults.next(PlatformCall::Capture, PlatformFault::Refused);
        let error = server.starts(&live).await.unwrap_err();
        assert!(matches!(error, WiringError::NotMade { .. }), "{error:?}");
        assert!(error.to_string().contains("release-1"), "{error}");
        assert_eq!(server.platform.faults.left(), 0);
    }
    server.starts(&live).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_base_from_another_image_than_the_one_in_the_settings_stops_the_start() {
    let (server, live) = (Server::new(), live_on("release-1"));
    server.ledger.save_base(&base("b")).await.unwrap();
    let release = release("release-1");
    let error = server.starts(&live).await.unwrap_err();
    assert_eq!(error, WiringError::OtherApp { release });
}

/// The image in the settings is of the first release. The live one came with an update.
#[tokio::test(start_paused = true)]
async fn a_later_release_brings_its_own_base_and_never_gets_ours() {
    let (server, live) = (Server::new(), live_on("release-2"));
    let error = server.starts(&live).await.unwrap_err();
    let release = release("release-2");
    assert_eq!(
        error,
        WiringError::NoBase {
            release: release.clone()
        }
    );
    assert_eq!(server.points().await, 0);
    server
        .ledger
        .save_base(&Base {
            release,
            ..base("b")
        })
        .await
        .unwrap();
    server.starts(&live).await.unwrap();
}

/// The program ends as soon as saving is paused.
struct EndsInThePause(Arc<FakeLive>);

impl Hook for EndsInThePause {
    fn at(&self, _: &Moment<'_>) -> Go {
        let gate = yours_testkit::run(self.0.gate(&World::Live));
        if gate == Ok(Gate::Closed) {
            Go::Stop
        } else {
            Go::On
        }
    }
}

impl Server {
    async fn leaves_a_copy(&self, live: &Arc<FakeLive>) {
        let ends = Arc::new(EndsInThePause(live.clone()));
        let program = self.program(live, ends).await;
        let taken = program
            .copier
            .take(&update("update-1"), &operation("copy-1"))
            .await;
        assert!(taken.is_err(), "{taken:?}");
        assert_eq!(live.gate(&World::Live).await, Ok(Gate::Closed));
    }
}

#[tokio::test(start_paused = true)]
async fn a_start_ends_a_copy_that_was_cut_off_and_people_can_save() {
    let (server, live) = (Server::new(), live_on("release-1"));
    server.leaves_a_copy(&live).await;
    server.starts(&live).await.unwrap();
    assert_eq!(live.gate(&World::Live).await, Ok(Gate::Open));
}

/// The first pass is not enough. Nobody else would ask again.
#[tokio::test(start_paused = true)]
async fn what_is_not_over_is_tried_again_until_it_is() {
    let (server, live) = (Server::new(), live_on("release-1"));
    server.leaves_a_copy(&live).await;
    let recovering = server.program(&live, Arc::new(NoHook)).await.recovering;
    for _ in 0..6 {
        live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    }
    assert!(!recovering.pass().await);
    let work = Background::start(vec![Arc::new(recovering)], RESTARTS);
    sleep(Recovering::EVERY / 2).await;
    assert_eq!(live.gate(&World::Live).await, Ok(Gate::Closed));
    sleep(Recovering::EVERY * 4).await;
    assert_eq!(live.gate(&World::Live).await, Ok(Gate::Open));
    assert_eq!(work.states(), [("recovering", WorkState::Done)]);
}

/// The live profile has no fake for them, and says which ones it waits for.
#[tokio::test(start_paused = true)]
async fn no_update_begins_while_a_side_of_it_is_not_built() {
    let (server, live) = (Server::new(), live_on("release-1"));
    let updates = server.program(&live, Arc::new(NoHook)).await.updates;
    let refused = updates.begin(&release("release-2")).await.unwrap_err();
    assert!(matches!(refused, NotBegun::Release(_)), "{refused:?}");
    for side in [
        "BuildAgain",
        "FourWay",
        "OldWithNew",
        "OpenYeses",
        "RecordsOfPeople",
        "Releases",
    ] {
        assert!(refused.to_string().contains(side), "{side}: {refused}");
    }
    assert_eq!(server.ledger.updates().await, Ok(vec![]));
    assert_eq!(updates.go_on().await, run::Now::NoUpdate);
}
