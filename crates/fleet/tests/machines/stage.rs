//! The fakes, a fleet on top of them, and short ways to use it.

use crate::watch::Watch;
use std::collections::BTreeMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{Epoch, MachineId, OperationId, PointId};
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{NoHook, Operation, OperationState};
use yours_core::ports::fleet::{Fleet, FleetError, NewBuild};
use yours_core::ports::guest::{Dialer, Limits, Method, PageRequest};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::platform::{
    Disks, Machines, Networks, Phase, PlatformError, Points, Size, Tag,
};
use yours_core::serves::{Serves, World};
use yours_core::version::VersionRecord;
use yours_fleet::machines::{MachineFleet, Outside, Settings};
use yours_testkit::build::{
    approved, built, epoch, file, operation, person, release, school_time, version,
};
use yours_testkit::fleet::private;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::platform::{FakePlatform, Server};
use yours_testkit::system::{FakeClock, FakeIds};

/// Tokio's clock stands still. It jumps to the next wait when nothing else is left to do.
pub fn runtime() -> Runtime {
    let mut builder = Builder::new_current_thread();
    builder.enable_time().start_paused(true).build().unwrap()
}

pub fn play<T>(test: impl Future<Output = T>) -> T {
    runtime().block_on(test)
}

/// Goes on when everybody else waits for something.
pub async fn settle() {
    tokio::time::sleep(Duration::from_millis(1)).await;
}

/// The private fork of this person, on the version `steps` with epoch 2.
pub fn fork_of(name: &str) -> Serves {
    fork(name, epoch(2))
}

pub fn fork(name: &str, epoch: Epoch) -> Serves {
    private(&version("steps"), &person(name), epoch)
}

pub fn shared() -> Serves {
    let version = version("steps");
    Serves::Shared { version }
}

/// Room for this many machines of the fleet's size.
pub fn room_for(machines: u64) -> Server {
    Server {
        total_bytes: machines * Settings::default().app.memory_bytes,
        system_bytes: 0,
        ..Server::default()
    }
}

/// Everything here is still there after a restart, only the fleet is new.
#[derive(Clone)]
pub struct Stage {
    pub platform: Arc<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub clock: Arc<FakeClock>,
    pub watch: Arc<Watch>,
    pub fleet: Arc<MachineFleet>,
    ids: Arc<FakeIds>,
    /// The test school of each release that asked for one.
    schools: Arc<Mutex<BTreeMap<String, PointId>>>,
    /// Something was made whose answer never came, and it appears later.
    pub has_late_things: bool,
}

/// What `/` shows in the app of `release-1`, and of `release-2`.
pub const FRONTS: [&str; 2] = ["the first app", "the next app"];

pub fn app(letter: &str) -> AppSource {
    let image = format!("class-app@sha256:{}", letter.repeat(64));
    let reference = ImageRef::new(image).unwrap();
    AppSource::Image { reference }
}

fn add_app(platform: &FakePlatform, app: &AppSource, files: &[(&str, &str)]) {
    let files = files.iter().map(|(path, text)| file(path, text));
    let inside = Inside {
        files: files.map(|file| (file.path, file.content)).collect(),
        ..Inside::default()
    };
    let AppSource::Image { reference } = app else {
        unreachable!("the tests use images")
    };
    platform.add_image(reference, Arc::new(PlainApp), inside);
}

fn new_fleet(
    watch: &Arc<Watch>,
    clock: &Arc<FakeClock>,
    ids: &Arc<FakeIds>,
    settings: Settings,
) -> Arc<MachineFleet> {
    let outside = Outside {
        machines: watch.clone(),
        points: watch.clone(),
        networks: watch.clone(),
        disks: watch.clone(),
        capacity: watch.clone(),
        dialer: watch.clone(),
        workspace: watch.clone(),
        ledger: watch.clone(),
        clock: clock.clone(),
        ids: ids.clone(),
        hook: Arc::new(NoHook),
    };
    Arc::new(MachineFleet::new(outside, settings))
}

impl Stage {
    /// Nothing is built yet.
    pub fn empty() -> Self {
        let platform = Arc::new(FakePlatform::default());
        for (letter, front) in ["a", "b"].into_iter().zip(FRONTS) {
            add_app(&platform, &app(letter), &[("pages/home.php", front)]);
        }
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let ids = Arc::new(FakeIds::default());
        let watch = Arc::new(Watch::new(platform.clone(), ledger.clone()));
        let fleet = new_fleet(&watch, &clock, &ids, Settings::default());
        Self {
            platform,
            ledger,
            clock,
            watch,
            fleet,
            ids,
            schools: Arc::default(),
            has_late_things: false,
        }
    }

    /// `release-1` and the version `steps` are built, and no machine runs. The version's record has
    /// its clean point, as the wish builder leaves it, and the owner approved it.
    pub async fn new() -> Self {
        let stage = Self::empty();
        let base = stage.base().await;
        stage.publish("steps", &base).await.unwrap();
        stage
    }

    /// The clean point of `release-1`. It is built only once.
    pub async fn base(&self) -> PointId {
        let first = release("release-1");
        let school = self.school("release-1").await;
        let base = self.fleet.build_base(&first, &app("a"), &school).await;
        base.unwrap()
    }

    /// The test school of this release. It is made only once.
    pub async fn school(&self, release: &str) -> PointId {
        let known = self.schools.lock().unwrap().get(release).cloned();
        if let Some(school) = known {
            return school;
        }
        let school = self.new_school().await;
        let mut schools = self.schools.lock().unwrap();
        schools.insert(release.to_owned(), school.clone());
        school
    }

    /// A clean point of a database, made by an operation that is done. Nothing else of it is left.
    pub async fn new_school(&self) -> PointId {
        let id = OperationId::random(&*self.ids);
        let done = Operation {
            id: id.clone(),
            kind: "school".to_owned(),
            input: serde_json::Value::Null,
            steps: vec![],
            state: OperationState::Done,
        };
        self.ledger.add_operation(&done).await.unwrap();
        let (point, machine) = self.capture_database(&id).await;
        let platform = &*self.platform;
        let network = platform.network(&machine).unwrap();
        let disk = platform.disk(&machine).unwrap();
        Machines::remove(platform, &machine).await.unwrap();
        Disks::remove(platform, &disk).await.unwrap();
        Networks::remove(platform, &network).await.unwrap();
        point
    }

    pub async fn with_room_for(machines: u64) -> Self {
        let stage = Self::new().await;
        stage.platform.set_server(room_for(machines));
        stage
    }

    pub async fn publish(&self, id: &str, parent: &PointId) -> Result<PointId, FleetError> {
        let build = NewBuild {
            version: version(id),
            parent: parent.clone(),
            files: vec![file("pages/steps.php", &format!("the page of {id}"))],
        };
        let point = self.fleet.publish(&build).await?;
        let mut record: VersionRecord = built(id);
        if let Some(build) = &mut record.build {
            build.clean_point = point.clone();
        }
        self.ledger.save_version(&record).await?;
        self.ledger.approve(&approved(&record).unwrap()).await?;
        Ok(point)
    }

    /// The program ended, and what it was doing ended with it. Call it outside of `play`: a runtime
    /// that ends takes everything along that the old fleet still did.
    pub fn restart(&self) -> Self {
        let watch = Arc::new(Watch::new(self.platform.clone(), self.ledger.clone()));
        Self {
            fleet: new_fleet(&watch, &self.clock, &self.ids, Settings::default()),
            watch,
            ..self.clone()
        }
    }

    /// Another fleet on the same fakes.
    pub fn fleet_with(&self, settings: Settings) -> Arc<MachineFleet> {
        new_fleet(&self.watch, &self.clock, &self.ids, settings)
    }

    pub async fn lease(&self, serves: &Serves) -> Result<Held, FleetError> {
        self.lease_in(&World::Live, serves).await
    }

    /// A lease, and a look at everything that must be true of its machine at this moment.
    pub async fn lease_in(&self, world: &World, serves: &Serves) -> Result<Held, FleetError> {
        let lease = self.fleet.lease(world, serves).await?;
        let machine = lease.machine().clone();
        self.watch.lease_begins(&machine);
        let held = Held {
            lease: Some(lease),
            machine: machine.clone(),
            watch: self.watch.clone(),
        };
        let phase = self.platform.phase(&machine).await;
        if phase != Ok(Phase::Running) {
            let what = format!("a lease on {machine}, which is {phase:?}");
            self.watch.wrong(what);
        }
        let row = self.ledger.machine(&machine).await.ok().flatten();
        let says = row.map(|row| (row.state, row.world, row.purpose));
        let right = (
            MachineState::Running,
            world.clone(),
            Purpose::App(serves.clone()),
        );
        if says.as_ref() != Some(&right) {
            let what = format!("a lease on {machine} for {serves:?}, the ledger says {says:?}");
            self.watch.wrong(what);
        }
        Ok(held)
    }

    /// Leases a machine and gives it back.
    pub async fn visit(&self, serves: &Serves) -> Result<MachineId, FleetError> {
        let held = self.lease(serves).await?;
        let machine = held.machine.clone();
        held.finish();
        Ok(machine)
    }

    /// Long enough for a fork without visitors to go to sleep.
    pub async fn put_idle_to_sleep(&self) {
        self.clock
            .pass(Settings::default().costs.times(0).sleep_after.as_secs());
        self.fleet.tidy().await.unwrap();
    }

    /// What the app of this machine shows at `path`.
    pub async fn page(&self, machine: &MachineId, method: Method, body: &str) -> String {
        let request = PageRequest {
            method,
            path: "/steps".to_owned(),
            headers: vec![],
            body: body.as_bytes().to_vec(),
        };
        let limits = Limits {
            time: Duration::from_secs(1),
            bytes: 1 << 20,
        };
        let page = Dialer::send(&*self.platform, machine, &request, limits).await;
        String::from_utf8(page.unwrap().body).unwrap()
    }

    pub async fn row(&self, machine: &MachineId) -> MachineRecord {
        self.ledger.machine(machine).await.unwrap().unwrap()
    }

    /// The rows of machines that are not gone.
    pub async fn rows(&self) -> Vec<MachineRecord> {
        let mut rows = self.ledger.machines().await.unwrap();
        rows.retain(|row| row.state != MachineState::Gone);
        rows
    }

    pub async fn phase(&self, machine: &MachineId) -> Result<Phase, PlatformError> {
        self.platform.phase(machine).await
    }

    /// A clean point of a database machine, which the fleet did not make.
    pub async fn database(&self) -> PointId {
        let made_by = operation("the-live-database");
        self.capture_database(&made_by).await.0
    }

    /// A copy has the size of its point, and this one has the size that the fleet counts with.
    pub async fn database_in_its_size(&self) -> PointId {
        let made_by = operation("a-live-database-in-its-size");
        let size = Settings::default().database;
        self.capture("database", 'd', &[], &made_by, size).await.0
    }

    /// A clean point whose app says that it is broken. The fleet itself never makes one.
    pub async fn broken_app(&self, text: &str) -> PointId {
        let files = [("pages/steps.php", text)];
        let made_by = operation("a-broken-app");
        let size = Settings::default().app;
        self.capture("broken", 'e', &files, &made_by, size).await.0
    }

    async fn capture_database(&self, made_by: &OperationId) -> (PointId, MachineId) {
        let size = Settings::default().app;
        self.capture("database", 'd', &[], made_by, size).await
    }

    async fn capture(
        &self,
        name: &str,
        letter: char,
        files: &[(&str, &str)],
        made_by: &OperationId,
        size: Size,
    ) -> (PointId, MachineId) {
        let digest = letter.to_string().repeat(64);
        let source = AppSource::Image {
            reference: ImageRef::new(format!("{name}@sha256:{digest}")).unwrap(),
        };
        add_app(&self.platform, &source, files);
        let AppSource::Image { reference } = &source else {
            unreachable!("it is an image")
        };
        let tag = |step| Tag {
            operation: made_by.clone(),
            step,
        };
        let platform = &*self.platform;
        let network = Networks::create(platform, &tag(0)).await.unwrap();
        let machine = Machines::create(platform, reference, size, &network, &tag(1)).await;
        let machine = machine.unwrap();
        platform.arrived(&machine).await.unwrap();
        let point = platform.capture(&machine, &tag(2)).await.unwrap();
        platform.ready(&point).await.unwrap();
        (point, machine)
    }

    /// Nothing happened that is never right.
    pub fn assert_clean(&self) {
        let wrong = self.watch.all_wrong();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}

/// An open lease that the watch knows about.
pub struct Held {
    lease: Option<Lease>,
    pub machine: MachineId,
    watch: Arc<Watch>,
}

impl Held {
    pub fn finish(mut self) {
        if let Some(lease) = self.lease.take() {
            self.watch.lease_ends(&self.machine);
            lease.finish();
        }
    }
}

/// The request was cancelled.
impl Drop for Held {
    fn drop(&mut self) {
        if self.lease.is_some() {
            self.watch.lease_ends(&self.machine);
        }
    }
}
