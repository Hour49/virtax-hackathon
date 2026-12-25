//! The fleet on top of the fake platform, so that `Dialer`, `Workspace` and `Identity` of the same
//! `FakePlatform` reach its machines, and the ledger knows them.
//!
//! What it leaves out: it never puts a machine to sleep by itself (`put_idle_to_sleep` does), and
//! `retire` does not wait for open leases. It acts as if their time limit was over.

use crate::fault::Faults;
use crate::guest::{GuestApp, Inside, PlainApp};
use crate::live::{DatabasePoint, FakeLive};
use crate::live_database::FakeDatabase;
use crate::lock;
use crate::platform::FakePlatform;
use crate::school::School;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::future::{pending, poll_fn};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{
    DiskId, MachineId, NetworkId, OperationId, PersonId, PointId, ReleaseId, TestWorldId, VersionId,
};
use yours_core::lease::{GivenBack, Lease};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{Operation, OperationState};
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, MadeFor, NewBuild, Retire, SecondMachine, TestWorld, WorldCopy,
};
use yours_core::ports::guest::{Dialer, Limits, Method, PageRequest, Workspace};
use yours_core::ports::ledger::{Ledger, change_version};
use yours_core::ports::live::{Gate, StoreError};
use yours_core::ports::platform::{
    Capacity, Machines, Networks, Phase, PlatformError, Points, Size, Tag,
};
use yours_core::ports::system::Clock;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::text::Invalid;
use yours_core::version::{Base, VersionRecord};

/// Every machine of the fake fleet has this size.
pub const SIZE: Size = Size {
    processors: 1,
    memory_bytes: 512 << 20,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FleetCall {
    BuildBase,
    Workspace,
    Publish,
    Lease,
    CopyWorld,
    FreeRoom,
    Retire,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetFault {
    /// The program ends in the middle, so the call never comes back: drop it. `copy_world` and
    /// `publish` have made one machine then, and nobody has written it down.
    Crash,
    Full,
    CannotStart,
    /// It takes too long and goes on. The next call finds it done.
    StillStarting,
    /// No answer, and it did not happen.
    Lost,
    /// No answer, and it happened.
    LostButDone,
}

struct Published {
    version: VersionId,
    operation: OperationId,
    /// `None` while it is being made, and for ever if it was cut off.
    point: Option<PointId>,
}

#[derive(Default)]
struct State {
    made: u32,
    /// Counts the leases, to know which machine was used last.
    leases: u64,

    versions: BTreeMap<VersionId, PointId>,
    /// Every `publish` of a version that is not retired, with what it made.
    published: Vec<Published>,
    /// The machines of the live world.
    machines: BTreeMap<Serves, MachineId>,
    /// Each with what its app machine runs.
    worlds: BTreeMap<TestWorldId, (TestWorld, WorldCopy)>,
    open: BTreeMap<MachineId, u32>,
    last_lease: BTreeMap<MachineId, u64>,
    given_back: Vec<(MachineId, GivenBack)>,
    rows: BTreeMap<PointId, DatabasePoint>,
}

/// The fake of `Fleet`.
pub struct FakeFleet {
    platform: Arc<FakePlatform>,
    ledger: Arc<dyn Ledger>,
    clock: Arc<dyn Clock>,
    live: Option<Arc<FakeLive>>,
    database: Option<Arc<FakeDatabase>>,
    state: Arc<Mutex<State>>,
    busy: AtomicBool,
    crashes: AtomicBool,
    pub faults: Faults<FleetCall, FleetFault>,
}

/// One call works at a time, so many calls for one machine start it once.
struct Turn<'a>(&'a AtomicBool);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn no_answer() -> FleetError {
    let why = "a planned lost answer".to_owned();
    PlatformError::Unknown { why }.into()
}

fn invalid(error: Invalid) -> FleetError {
    let why = error.to_string();
    PlatformError::Refused { why }.into()
}

fn cannot_start(why: impl Into<String>) -> FleetError {
    FleetError::CannotStart { why: why.into() }
}

fn image_of(app: &AppSource) -> Result<ImageRef, FleetError> {
    match app {
        AppSource::Image { reference } => Ok(reference.clone()),
        AppSource::Source { sha256, .. } => {
            ImageRef::new(format!("app@sha256:{sha256}")).map_err(invalid)
        }
    }
}

/// The kind of the operation that makes a test world. Its input is the `MadeFor`.
const COPY_WORLD: &str = "copy-world";

/// Where a new machine belongs.
struct Place<'a> {
    operation: &'a OperationId,
    network: &'a NetworkId,
    world: &'a World,
}

impl FakeFleet {
    pub fn new(
        platform: Arc<FakePlatform>,
        ledger: Arc<dyn Ledger>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            platform,
            ledger,
            clock,
            live: None,
            database: None,
            state: Arc::default(),
            busy: AtomicBool::new(false),
            crashes: AtomicBool::new(false),
            faults: Faults::default(),
        }
    }

    /// Test worlds then have rows too: `copy_world` leaves them in the machine of the database, and the
    /// world gets them with `Connections::connect`.
    pub fn with_live(mut self, live: Arc<FakeLive>) -> Self {
        self.live = Some(live);
        self
    }

    /// A test world from a point of this database then has the rows that the point holds.
    pub fn with_database(mut self, database: Arc<FakeDatabase>) -> Self {
        self.database = Some(database);
        self
    }

    /// `build_base` finds this app then.
    pub fn add_app(
        &self,
        source: &AppSource,
        app: Arc<dyn GuestApp>,
        inside: Inside,
    ) -> Result<(), FleetError> {
        self.platform.add_image(&image_of(source)?, app, inside);
        Ok(())
    }

    /// A point of the live database, for `WorldCopy`. With `with_live`, it holds the rows of now.
    pub async fn capture_database(&self) -> Result<PointId, FleetError> {
        let live = self.live.as_ref();
        let rows = live.map(|live| live.point(&World::Live)).transpose();
        self.point_of_database(rows.map_err(store)?).await
    }

    /// The test school of this release, for `build_base`.
    pub async fn capture_school(&self, release: &ReleaseId) -> Result<PointId, FleetError> {
        let school = FakeLive::new(School::invented(), release.clone());
        let rows = school.point(&World::Live).map_err(store)?;
        self.point_of_database(Some(rows)).await
    }

    async fn point_of_database(&self, rows: Option<DatabasePoint>) -> Result<PointId, FleetError> {
        let _turn = self.turn().await;
        let image = ImageRef::new(format!("database@sha256:{}", "d".repeat(64)));
        let image = image.map_err(invalid)?;
        self.platform
            .add_image(&image, Arc::new(PlainApp), Inside::default());
        let point = self.point_of_image(&image).await?;
        if let Some(rows) = rows {
            lock(&self.state).rows.insert(point.clone(), rows);
        }
        Ok(point)
    }

    /// Every machine without an open lease goes to sleep, as it would after a while.
    pub async fn put_idle_to_sleep(&self) -> Result<Vec<MachineId>, FleetError> {
        let _turn = self.turn().await;
        let mut asleep = Vec::new();
        while let Some(machine) = self.sleep_longest_idle().await? {
            asleep.push(machine);
        }
        Ok(asleep)
    }

    pub fn open_leases(&self, machine: &MachineId) -> u32 {
        let state = lock(&self.state);
        state.open.get(machine).copied().unwrap_or_default()
    }

    /// What this test world was made of. `None`: there is no such world, or not any more.
    pub fn copy_of(&self, world: &TestWorldId) -> Option<WorldCopy> {
        let state = lock(&self.state);
        state.worlds.get(world).map(|(_, copy)| copy.clone())
    }

    /// How every lease ended, in order.
    pub fn given_back(&self) -> Vec<(MachineId, GivenBack)> {
        lock(&self.state).given_back.clone()
    }

    async fn turn(&self) -> Turn<'_> {
        poll_fn(|context| {
            if self.busy.swap(true, Ordering::Acquire) {
                context.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(Turn(&self.busy))
            }
        })
        .await
    }

    async fn planned<T>(
        &self,
        call: FleetCall,
        work: impl Future<Output = Result<T, FleetError>>,
    ) -> Result<T, FleetError> {
        let _turn = self.turn().await;
        match self.faults.take(&call) {
            None => work.await,
            Some(FleetFault::Crash) => {
                self.crashes.store(true, Ordering::Release);
                let _done = work.await;
                // It made no machine, so nothing stopped it. The next call has to go on.
                self.crashes.store(false, Ordering::Release);
                pending().await
            }
            Some(FleetFault::Full) => Err(FleetError::Full),
            Some(FleetFault::CannotStart) => Err(cannot_start("a planned failure")),
            Some(FleetFault::Lost) => Err(no_answer()),
            Some(FleetFault::LostButDone) => {
                work.await?;
                Err(no_answer())
            }
            Some(FleetFault::StillStarting) => {
                work.await?;
                Err(FleetError::StillStarting)
            }
        }
    }

    fn operation(&self) -> Result<OperationId, FleetError> {
        let mut state = lock(&self.state);
        state.made += 1;
        OperationId::new(format!("fleet-{:04}", state.made)).map_err(invalid)
    }

    /// The bases are in the ledger. The fleet does not know which of them is live.
    async fn point_of(&self, serves: &Serves) -> Result<PointId, FleetError> {
        let point = match serves {
            Serves::Everyone { release } => {
                let base = self.ledger.base(release).await?;
                base.map(|base| base.point)
            }
            Serves::Shared { version } | Serves::Private { version, .. } => {
                lock(&self.state).versions.get(version).cloned()
            }
        };
        point.ok_or(FleetError::NotBuilt)
    }

    /// A copy of the boot disk of a point that somebody named.
    async fn boot_disk(&self, point: &PointId, tag: &Tag) -> Result<DiskId, FleetError> {
        match self.platform.copy_boot_disk(point, tag).await {
            Err(PlatformError::Gone) => Err(FleetError::NotBuilt),
            other => Ok(other?),
        }
    }

    async fn network(&self, operation: &OperationId) -> Result<NetworkId, FleetError> {
        let tag = Tag {
            operation: operation.clone(),
            step: 0,
        };
        Ok(Networks::create(&*self.platform, &tag).await?)
    }

    /// A fork that runs and is in the ledger. When the server is full, the machine that was idle
    /// longest goes to sleep first.
    async fn fork(
        &self,
        point: &PointId,
        purpose: Purpose,
        place: &Place<'_>,
    ) -> Result<MachineId, FleetError> {
        let tag = |step| Tag {
            operation: place.operation.clone(),
            step,
        };
        let first = match purpose {
            Purpose::Database => 3,
            Purpose::App(_) | Purpose::Workspace { .. } => 1,
        };
        let disk = self.boot_disk(point, &tag(first)).await?;
        let tag = tag(first + 1);
        let machine = loop {
            let made = self.platform.start_from(point, &disk, place.network, &tag);
            match made.await {
                Err(PlatformError::Full { .. }) => self.make_room().await?,
                other => break other?,
            }
        };
        self.platform.arrived(&machine).await?;
        self.crash_here().await;
        self.record(&machine, disk, purpose, place).await?;
        Ok(machine)
    }

    /// If a crash is planned, nothing after this happens.
    async fn crash_here(&self) {
        if self.crashes.swap(false, Ordering::AcqRel) {
            pending::<()>().await;
        }
    }

    async fn record(
        &self,
        machine: &MachineId,
        disk: DiskId,
        purpose: Purpose,
        place: &Place<'_>,
    ) -> Result<(), FleetError> {
        let record = MachineRecord {
            id: machine.clone(),
            world: place.world.clone(),
            purpose,
            state: MachineState::Running,
            operation: place.operation.clone(),
            disk,
            network: place.network.clone(),
            last_used: self.clock.now(),
            sleeps: 0,
        };
        Ok(self.ledger.save_machine(&record).await?)
    }

    /// Does the app inside answer its health page?
    async fn is_healthy(&self, machine: &MachineId) -> Result<(), FleetError> {
        let request = PageRequest {
            method: Method::Get,
            path: "/health".to_owned(),
            headers: vec![],
            body: vec![],
        };
        let limits = Limits {
            time: Duration::from_secs(10),
            bytes: 1 << 20,
        };
        match self.platform.send(machine, &request, limits).await {
            Ok(page) if page.status == 200 => Ok(()),
            Ok(page) => Err(cannot_start(format!(
                "the health page says {}",
                page.status
            ))),
            Err(error) => Err(cannot_start(error.to_string())),
        }
    }

    async fn make_room(&self) -> Result<(), FleetError> {
        let slept = self.sleep_longest_idle().await?;
        slept.map(|_| ()).ok_or(FleetError::Full)
    }

    async fn sleep_longest_idle(&self) -> Result<Option<MachineId>, FleetError> {
        let longest = self.awake_and_idle().await?.into_iter().next();
        if let Some(machine) = &longest {
            self.platform.sleep(machine).await?;
            self.note(machine, MachineState::Sleeping).await?;
        }
        Ok(longest)
    }

    /// The one that was used longest ago comes first.
    async fn awake_and_idle(&self) -> Result<Vec<MachineId>, FleetError> {
        let mut idle: Vec<(u64, MachineId)> = {
            let state = lock(&self.state);
            let machines = state.machines.values();
            let idle = machines.filter(|id| !state.open.contains_key(*id));
            idle.map(|id| {
                let last = state.last_lease.get(id).copied().unwrap_or_default();
                (last, id.clone())
            })
            .collect()
        };
        idle.sort();
        let mut awake = Vec::new();
        for (_, machine) in idle {
            match self.platform.phase(&machine).await {
                Ok(Phase::Running) => awake.push(machine),
                Ok(_) | Err(PlatformError::Gone) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(awake)
    }

    /// Writes the new state of a machine into the ledger.
    async fn note(&self, machine: &MachineId, state: MachineState) -> Result<(), FleetError> {
        note(self.ledger.as_ref(), machine, state).await
    }

    /// A clean point of an image: started, looked at, and never used by a person.
    async fn point_of_image(&self, image: &ImageRef) -> Result<PointId, FleetError> {
        let operation = self.operation()?;
        let point = self.point_of_new_machine(image, &operation).await;
        self.platform.discard(&operation);
        point
    }

    async fn point_of_new_machine(
        &self,
        image: &ImageRef,
        operation: &OperationId,
    ) -> Result<PointId, FleetError> {
        let network = self.network(operation).await?;
        let tag = Tag {
            operation: operation.clone(),
            step: 1,
        };
        let made = Machines::create(&*self.platform, image, SIZE, &network, &tag).await;
        let machine = made?;
        self.platform.arrived(&machine).await?;
        self.clean_point(&machine).await
    }

    async fn clean_point(&self, machine: &MachineId) -> Result<PointId, FleetError> {
        self.is_healthy(machine).await?;
        // The point has an operation of its own, because the machine goes away.
        let tag = Tag {
            operation: self.operation()?,
            step: 0,
        };
        let point = self.platform.capture(machine, &tag).await?;
        self.platform.ready(&point).await?;
        Ok(point)
    }

    async fn publish_from(
        &self,
        build: &NewBuild,
        operation: &OperationId,
    ) -> Result<PointId, FleetError> {
        let network = self.network(operation).await?;
        let tag = |step| Tag {
            operation: operation.clone(),
            step,
        };
        let disk = self.boot_disk(&build.parent, &tag(1)).await?;
        let tag = tag(2);
        let fork = self
            .platform
            .start_from(&build.parent, &disk, &network, &tag);
        let fork = fork.await?;
        self.platform.arrived(&fork).await?;
        self.crash_here().await;
        self.platform.write(&fork, &build.files).await?;
        self.clean_point(&fork).await
    }

    /// Makes a known machine ready: a sleeping one is woken. `false`: it failed or is gone, so it
    /// needs a replacement.
    async fn is_usable(&self, machine: &MachineId) -> Result<bool, FleetError> {
        match self.platform.phase(machine).await {
            Ok(Phase::Running) => Ok(true),
            Ok(Phase::Moving) => {
                self.platform.arrived(machine).await?;
                Ok(true)
            }
            Ok(Phase::Asleep) => {
                loop {
                    match self.platform.wake(machine).await {
                        Err(PlatformError::Full { .. }) => self.make_room().await?,
                        other => break other?,
                    }
                }
                self.note(machine, MachineState::Running).await?;
                Ok(true)
            }
            Ok(Phase::Failed | Phase::Stopped) | Err(PlatformError::Gone) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    /// The app machine of a test world. It is never replaced: what happened in the world is in it.
    async fn world_machine(
        &self,
        id: &TestWorldId,
        serves: &Serves,
    ) -> Result<MachineId, FleetError> {
        let known = lock(&self.state).worlds.get(id).cloned();
        let (world, copy) = known.ok_or(FleetError::NotBuilt)?;
        let second = world.beside.filter(|second| second.serves == *serves);
        let first = (copy.serves == *serves).then_some(world.app);
        let machine = first.or(second.map(|second| second.app));
        let machine = machine.ok_or(FleetError::NotBuilt)?;
        if self.is_usable(&machine).await? {
            Ok(machine)
        } else {
            Err(cannot_start("the machine of the test world failed"))
        }
    }

    /// The machine for this kind of visitor in the live world: running, woken or new.
    async fn live_machine(&self, serves: &Serves) -> Result<MachineId, FleetError> {
        let known = lock(&self.state).machines.get(serves).cloned();
        if let Some(machine) = known {
            if self.is_usable(&machine).await? {
                return Ok(machine);
            }
            self.remove_all(vec![machine]).await?;
            lock(&self.state).machines.remove(serves);
        }
        let point = self.point_of(serves).await?;
        let operation = self.operation()?;
        let started = async {
            let network = self.network(&operation).await?;
            let place = Place {
                operation: &operation,
                network: &network,
                world: &World::Live,
            };
            let purpose = Purpose::App(serves.clone());
            let machine = self.fork(&point, purpose, &place).await?;
            if let Err(error) = self.is_healthy(&machine).await {
                self.note(&machine, MachineState::Gone).await?;
                return Err(error);
            }
            Ok(machine)
        };
        let machine = started
            .await
            .inspect_err(|_| self.platform.discard(&operation))?;
        let mut state = lock(&self.state);
        state.machines.insert(serves.clone(), machine.clone());
        Ok(machine)
    }

    fn lend(&self, machine: MachineId, at_end: impl FnOnce() + Send + 'static) -> Lease {
        let shared = Arc::clone(&self.state);
        let mut state = lock(&self.state);
        state.leases += 1;
        let number = state.leases;
        state.last_lease.insert(machine.clone(), number);
        *state.open.entry(machine.clone()).or_default() += 1;
        let id = machine.clone();
        Lease::new(machine, move |how| {
            {
                let mut state = lock(&shared);
                let left = state.open.get(&id).copied().unwrap_or_default();
                if left > 1 {
                    state.open.insert(id.clone(), left - 1);
                } else {
                    state.open.remove(&id);
                }
                state.given_back.push((id, how));
            }
            at_end();
        })
    }

    async fn start_workspace(&self, from: &PointId) -> Result<Lease, FleetError> {
        let operation = self.operation()?;
        let world = TestWorldId::new(operation.as_str()).map_err(invalid)?;
        let world = World::Test(world);
        let started = async {
            let network = self.network(&operation).await?;
            let place = Place {
                operation: &operation,
                network: &network,
                world: &world,
            };
            let purpose = Purpose::Workspace { from: from.clone() };
            self.fork(from, purpose, &place).await
        };
        let machine = started
            .await
            .inspect_err(|_| self.platform.discard(&operation))?;
        // Nobody retires a workspace: it goes away with its lease.
        let (platform, ledger) = (Arc::clone(&self.platform), Arc::clone(&self.ledger));
        let id = machine.clone();
        Ok(self.lend(machine, move || {
            platform.discard(&operation);
            // The machine is gone either way. A test that plans a ledger failure sees the old row.
            drop(crate::run(note(ledger.as_ref(), &id, MachineState::Gone)));
        }))
    }

    async fn start_world(
        &self,
        copy: &WorldCopy,
        id: &TestWorldId,
        operation: &OperationId,
    ) -> Result<TestWorld, FleetError> {
        let network = self.network(operation).await?;
        let world = World::Test(id.clone());
        let place = Place {
            operation,
            network: &network,
            world: &world,
        };
        let database = self.fork(&copy.database, Purpose::Database, &place).await?;
        if let Some(live) = &self.live {
            let kept = lock(&self.state).rows.get(&copy.database).cloned();
            let points = self.database.as_ref();
            // Its gate is as it was: closed in a copy of the live database, and open in a test school.
            let rows = match points.and_then(|points| points.rows(&copy.database)) {
                Some(rows) => rows,
                // A point that was taken with `Points::capture` has the rows of now.
                None => {
                    let rows = kept.map_or_else(|| live.point(&World::Live), Ok);
                    rows.map_err(store)?.with_gate(Gate::Closed)
                }
            };
            // As in the product: no world has them until somebody connects it to this machine.
            live.leave_in(database.clone(), rows);
        }
        let app = Purpose::App(copy.serves.clone());
        let app = self.fork(&copy.app, app, &place).await?;
        self.is_healthy(&app).await?;
        let mut beside = None;
        if let Some(second) = &copy.beside {
            let purpose = Purpose::App(second.serves.clone());
            let app = self.fork(&second.app, purpose, &place).await?;
            self.is_healthy(&app).await?;
            let serves = second.serves.clone();
            beside = Some(SecondMachine { app, serves });
        }
        Ok(TestWorld {
            id: id.clone(),
            app,
            database,
            beside,
        })
    }

    async fn begin(&self, operation: &OperationId, input: Value) -> Result<(), FleetError> {
        let operation = Operation {
            id: operation.clone(),
            kind: COPY_WORLD.to_owned(),
            input,
            steps: vec![],
            state: OperationState::Open,
        };
        Ok(self.ledger.add_operation(&operation).await?)
    }

    /// The operations that are open, and those that the machines in the ledger name. An operation
    /// becomes `Undone` last, so whatever fails before is found again, also when all its machines are
    /// gone already.
    async fn retire_worlds(&self, made_for: &MadeFor) -> Result<(), FleetError> {
        let mut found = self.ledger.open_operations().await?;
        let rows = self.ledger.machines().await?;
        for row in &rows {
            if found.iter().all(|one| one.id != row.operation) {
                found.extend(self.ledger.operation(&row.operation).await?);
            }
        }
        let input = json!(made_for);
        let undone = OperationState::Undone;
        found.retain(|one| one.kind == COPY_WORLD && one.input == input && one.state != undone);
        for operation in found {
            self.platform.discard(&operation.id);
            let its = rows.iter().filter(|row| row.operation == operation.id);
            for row in its.filter(|row| row.state != MachineState::Gone) {
                self.note(&row.id, MachineState::Gone).await?;
            }
            lock(&self.state)
                .worlds
                .retain(|world, _| world.as_str() != operation.id.as_str());
            self.ledger.set_state(&operation.id, undone).await?;
        }
        Ok(())
    }

    /// Also what a `publish` left that was cut off, or whose answer nobody got.
    async fn retire_version(&self, version: &VersionId) -> Result<(), FleetError> {
        self.retire_machines(|serves| runs(serves, version)).await?;
        let made: Vec<_> = {
            let state = lock(&self.state);
            let made = state.published.iter().filter(|one| one.version == *version);
            made.map(|one| (one.operation.clone(), one.point.clone()))
                .collect()
        };
        for (operation, point) in made {
            self.platform.discard(&operation);
            if let Some(point) = point {
                Points::remove(&*self.platform, &point).await?;
            }
        }
        if let Some(row) = self.ledger.version(version).await? {
            let gone = |row: &VersionRecord| {
                let build = None;
                row.build.is_some().then(|| VersionRecord {
                    build,
                    ..row.clone()
                })
            };
            let _ = change_version(&*self.ledger, row, gone).await?;
        }
        let mut state = lock(&self.state);
        state.versions.remove(version);
        state.published.retain(|one| one.version != *version);
        Ok(())
    }

    /// `NotBuilt` for a point that is gone or never was.
    async fn is_there(&self, point: &PointId) -> Result<(), FleetError> {
        match self.platform.ready(point).await {
            Err(PlatformError::Gone) => Err(FleetError::NotBuilt),
            other => Ok(other?),
        }
    }

    async fn remove_all(&self, machines: Vec<MachineId>) -> Result<(), FleetError> {
        for machine in machines {
            let record = self.ledger.machine(&machine).await?;
            if let Some(record) = record {
                self.platform.discard(&record.operation);
            }
            self.note(&machine, MachineState::Gone).await?;
        }
        Ok(())
    }

    /// Each machine is forgotten only when it is gone, so a retirement that failed can be repeated.
    async fn retire_machines(&self, goes: impl Fn(&Serves) -> bool) -> Result<(), FleetError> {
        let old: Vec<_> = {
            let state = lock(&self.state);
            let old = state.machines.iter().filter(|(serves, _)| goes(serves));
            old.map(|(serves, id)| (serves.clone(), id.clone()))
                .collect()
        };
        for (serves, machine) in old {
            self.remove_all(vec![machine]).await?;
            lock(&self.state).machines.remove(&serves);
        }
        Ok(())
    }
}

fn runs(serves: &Serves, version: &VersionId) -> bool {
    serves.app_version() == AppVersion::Wish(version.clone())
}

fn store(error: StoreError) -> FleetError {
    let why = format!("the fake database: {error}");
    PlatformError::Refused { why }.into()
}

async fn note(
    ledger: &dyn Ledger,
    machine: &MachineId,
    state: MachineState,
) -> Result<(), FleetError> {
    if let Some(record) = ledger.machine(machine).await? {
        let record = MachineRecord { state, ..record };
        ledger.save_machine(&record).await?;
    }
    Ok(())
}

/// A person's own fork of a version.
pub fn private(version: &VersionId, person: &PersonId, epoch: yours_core::ids::Epoch) -> Serves {
    Serves::Private {
        version: version.clone(),
        person: person.clone(),
        epoch,
    }
}

impl Fleet for FakeFleet {
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        Box::pin(self.planned(FleetCall::BuildBase, async move {
            if let Some(base) = self.ledger.base(release).await? {
                let is_same = base.app == *app && base.school == *school;
                return is_same.then_some(base.point).ok_or(FleetError::OtherBase);
            }
            let bases = self.ledger.bases().await?;
            if bases.iter().any(|base| base.school == *school) {
                return Err(FleetError::OtherBase);
            }
            self.is_there(school).await?;
            let base = Base {
                release: release.clone(),
                app: app.clone(),
                point: self.point_of_image(&image_of(app)?).await?,
                school: school.clone(),
            };
            if let Err(error) = self.ledger.save_base(&base).await {
                // Nobody would know the point any more. The row goes first: it may be stored after
                // all, and must not name a point that is gone.
                self.ledger.remove_base(release).await?;
                Points::remove(&*self.platform, &base.point).await?;
                return Err(error.into());
            }
            Ok(base.point)
        }))
    }

    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        Box::pin(self.planned(FleetCall::Workspace, self.start_workspace(from)))
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        Box::pin(self.planned(FleetCall::Publish, async move {
            let operation = self.operation()?;
            lock(&self.state).published.push(Published {
                version: build.version.clone(),
                operation: operation.clone(),
                point: None,
            });
            let point = self.publish_from(build, &operation).await;
            self.platform.discard(&operation);
            let point = point?;
            let mut state = lock(&self.state);
            for one in &mut state.published {
                if one.operation == operation {
                    one.point = Some(point.clone());
                }
            }
            state.versions.insert(build.version.clone(), point.clone());
            Ok(point)
        }))
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        Box::pin(self.planned(FleetCall::Lease, async move {
            let machine = match world {
                World::Live => self.live_machine(serves).await?,
                World::Test(id) => self.world_machine(id, serves).await?,
            };
            Ok(self.lend(machine, || {}))
        }))
    }

    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        Box::pin(self.planned(FleetCall::CopyWorld, async move {
            let operation = self.operation()?;
            let id = TestWorldId::new(operation.as_str()).map_err(invalid)?;
            // After a crash, only this says what the machines are for.
            let made_for = json!(copy.made_for);
            self.begin(&operation, made_for).await?;
            let world = self.start_world(copy, &id, &operation).await;
            let world = world.inspect_err(|_| self.platform.discard(&operation))?;
            let done = OperationState::Done;
            self.ledger.set_state(&operation, done).await?;
            let known = (world.clone(), copy.clone());
            lock(&self.state).worlds.insert(id, known);
            Ok(world)
        }))
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        // Not beside a call that makes machines: half of a world would count.
        Box::pin(self.planned(FleetCall::FreeRoom, async move {
            Ok(FreeRoom {
                bytes: self.platform.room().await?.left_bytes(),
                idle_bytes: SIZE.memory_bytes * self.awake_and_idle().await?.len() as u64,
                app_bytes: SIZE.memory_bytes,
                database_bytes: SIZE.memory_bytes,
            })
        }))
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(self.planned(FleetCall::Retire, async move {
            match what {
                Retire::World(id) => {
                    let world = lock(&self.state).worlds.get(id).cloned();
                    let machines = world.map_or_else(Vec::new, |(world, _)| {
                        let second = world.beside.map(|second| second.app);
                        [world.app, world.database]
                            .into_iter()
                            .chain(second)
                            .collect()
                    });
                    self.remove_all(machines).await?;
                    lock(&self.state).worlds.remove(id);
                    Ok(())
                }
                Retire::Worlds(made_for) => self.retire_worlds(made_for).await,
                Retire::Machines(version) => {
                    self.retire_machines(|serves| runs(serves, version)).await
                }
                Retire::OldForks(now) => {
                    let is_old = |serves: &Serves| match serves {
                        Serves::Private { person, epoch, .. } => {
                            now.get(person).is_some_and(|now| epoch < now)
                        }
                        Serves::Everyone { .. } | Serves::Shared { .. } => false,
                    };
                    self.retire_machines(is_old).await
                }
                Retire::Release(release) => {
                    let is_its = |serves: &Serves| {
                        matches!(serves, Serves::Everyone { release: of } if of == release)
                    };
                    self.retire_machines(is_its).await?;
                    if let Some(base) = self.ledger.base(release).await? {
                        Points::remove(&*self.platform, &base.point).await?;
                        Points::remove(&*self.platform, &base.school).await?;
                    }
                    Ok(self.ledger.remove_base(release).await?)
                }
                Retire::Version(version) => self.retire_version(version).await,
            }
        }))
    }
}
