//! What the copy talks to: the fakes, with a place around every call where the program can end.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::Answer;
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{DiskId, MachineId, NetworkId, PointId, ReleaseId, TestWorldId};
use yours_core::lease::Lease;
use yours_core::operation::StepError;
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::live::{Gate, LiveRelease, ReleaseState, StoreError, Switch, SwitchError};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{
    Disks, Machines, Networks, Phase, PlatformError, Points, Seen, Size, Tag, Which,
};
use yours_core::ports::router::PageGate;
use yours_core::serves::{Serves, World};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, SIZE};
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::live::{DatabasePoint, FakeLive};
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_updates::copy::{PauseLimit, SchoolMaker};

/// A call that can be left in the middle.
pub struct Going<'a, T>(Pin<Box<dyn Future<Output = T> + 'a>>);

impl<'a, T> Going<'a, T> {
    pub fn new(call: impl Future<Output = T> + 'a) -> Self {
        Self(Box::pin(call))
    }

    /// `None`: it waits for something that does not come. The fakes never wait by themselves.
    pub fn go_on(&mut self) -> Option<T> {
        let mut context = Context::from_waker(Waker::noop());
        (0..5).find_map(|_| match self.0.as_mut().poll(&mut context) {
            Poll::Ready(answer) => Some(answer),
            Poll::Pending => None,
        })
    }
}

/// One of the fakes, as the program sees it.
pub struct Seam<T> {
    pub inner: Arc<T>,
    pub places: Arc<Places>,
}

macro_rules! through {
    ($self:ident, $name:literal, $call:expr) => {
        Box::pin($self.places.around($name, $call))
    };
}

/// The people have waited long enough as soon as a call hangs.
pub struct Limit(pub Arc<Places>);

impl PauseLimit for Limit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.0.note("the pause begins");
        Box::pin(poll_fn(|_| {
            if self.0.is_hanging() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strange {
    /// The fleet names the machine of the live database.
    NamesTheLiveOne,
    /// Saving is open in the new world.
    IsOpen,
}

pub type Oddity = Arc<Mutex<Option<Strange>>>;

/// Until the data service is connected to a machine, the connections from the point hold their locks,
/// and nothing can be done in its world. That was so in 60 of 60 copies.
impl Connections for Seam<FakeConnections> {
    fn connect<'a>(
        &'a self,
        world: &'a World,
        machine: &'a MachineId,
    ) -> Answer<'a, (), StoreError> {
        through!(self, "connect", self.inner.connect(world, machine))
    }
    fn disconnect<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        through!(self, "disconnect", self.inner.disconnect(world))
    }
}

/// The router's gate. It writes down when somebody's save would be refused although it could wait.
pub struct Pages {
    pub gate: FakeGate,
    pub live: Arc<FakeLive>,
    pub refused: Mutex<Vec<&'static str>>,
}

impl Pages {
    pub fn new(live: Arc<FakeLive>) -> Self {
        Self {
            gate: FakeGate::default(),
            live,
            refused: Mutex::default(),
        }
    }

    fn database(&self) -> Gate {
        self.live.point(&World::Live).unwrap().gate()
    }
}

impl PageGate for Seam<Pages> {
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        panic!("a copy never holds pages")
    }
    fn open(&self) {
        panic!("a copy never lets pages into a switch")
    }
    fn hold_saves(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        through!(self, "hold saves", self.inner.gate.hold_saves())
    }
    fn let_saves_go(&self) {
        self.places.note("let saves go");
        if self.inner.database() == Gate::Closed {
            let what = "saves go on before the database takes them";
            self.inner.refused.lock().unwrap().push(what);
        }
        self.inner.gate.let_saves_go();
    }
}

pub struct State {
    pub live: Arc<FakeLive>,
    pub pages: Arc<Pages>,
    pub connections: Arc<FakeConnections>,
}

impl State {
    fn reaches(&self, world: &World) -> Result<(), StoreError> {
        if *world == World::Live || self.connections.to(world).is_some() {
            return Ok(());
        }
        let why = "old connections hold their locks".to_owned();
        Err(StoreError::Failed { why })
    }
}

impl ReleaseState for Seam<State> {
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        through!(self, "live", async {
            self.inner.reaches(world)?;
            self.inner.live.live(world).await
        })
    }
    fn gate<'a>(&'a self, world: &'a World) -> Answer<'a, Gate, StoreError> {
        through!(self, "gate", async {
            self.inner.reaches(world)?;
            self.inner.live.gate(world).await
        })
    }
    fn close_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        through!(self, "pause saves", async {
            self.inner.reaches(world)?;
            let pages = &self.inner.pages;
            if *world == World::Live && !pages.gate.holds_saves() {
                let what = "the database is paused before the router holds saves";
                pages.refused.lock().unwrap().push(what);
            }
            self.inner.live.close_gate(world).await
        })
    }
    fn open_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        through!(self, "let saves in", async {
            self.inner.reaches(world)?;
            self.inner.live.open_gate(world).await
        })
    }
    fn migrate<'a>(
        &'a self,
        world: &'a World,
        migrations: &'a [Migration],
    ) -> Answer<'a, (), StoreError> {
        self.inner.live.migrate(world, migrations)
    }
    fn switch<'a>(&'a self, world: &'a World, switch: &'a Switch) -> Answer<'a, (), SwitchError> {
        self.inner.live.switch(world, switch)
    }
}

impl LiveDatabase for Seam<FakeDatabase> {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        through!(self, "which machine", self.inner.machine())
    }
    fn stand_still(&self) -> Answer<'_, (), PlatformError> {
        panic!("a copy lets people read, so the live database goes on")
    }
    fn go_on(&self) -> Answer<'_, (), PlatformError> {
        panic!("a copy lets people read, so the live database goes on")
    }
    fn go_back<'a>(&'a self, _: &'a PointId, _: &'a Tag) -> Answer<'a, (), StepError> {
        panic!("a copy never goes back")
    }
}

impl<T: Points> Points for Seam<T> {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        self.places.note(&format!("a point of {machine}"));
        through!(self, "take a point", self.inner.capture(machine, tag))
    }
    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        through!(self, "point is ready", self.inner.ready(point))
    }
    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, DiskId, PlatformError> {
        through!(self, "copy a disk", self.inner.copy_boot_disk(point, tag))
    }
    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        through!(self, "remove a point", Points::remove(&*self.inner, point))
    }
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError> {
        through!(self, "list points", Points::list(&*self.inner, which))
    }
}

impl Machines for Seam<FakePlatform> {
    fn create<'a>(
        &'a self,
        image: &'a ImageRef,
        size: Size,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Machines::create(&*self.inner, image, size, network, tag)
    }
    fn start_from<'a>(
        &'a self,
        point: &'a PointId,
        boot: &'a DiskId,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        through!(
            self,
            "start",
            self.inner.start_from(point, boot, network, tag)
        )
    }
    fn phase<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, Phase, PlatformError> {
        through!(self, "phase", self.inner.phase(machine))
    }
    fn arrived<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        through!(self, "arrived", self.inner.arrived(machine))
    }
    fn sleep<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        self.inner.sleep(machine)
    }
    fn wake<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        self.inner.wake(machine)
    }
    fn pause<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        through!(self, "pause", self.inner.pause(machine))
    }
    fn resume<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        through!(self, "resume", self.inner.resume(machine))
    }
    fn remove<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        let call = Machines::remove(&*self.inner, machine);
        through!(self, "remove a machine", call)
    }
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<MachineId>>, PlatformError> {
        through!(self, "list machines", Machines::list(&*self.inner, which))
    }
}

impl Networks for Seam<FakePlatform> {
    fn create<'a>(&'a self, tag: &'a Tag) -> Answer<'a, NetworkId, PlatformError> {
        through!(self, "make a network", Networks::create(&*self.inner, tag))
    }
    fn remove<'a>(&'a self, network: &'a NetworkId) -> Answer<'a, (), PlatformError> {
        let call = Networks::remove(&*self.inner, network);
        through!(self, "remove a network", call)
    }
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<NetworkId>>, PlatformError> {
        through!(self, "list networks", Networks::list(&*self.inner, which))
    }
}

impl Disks for Seam<FakePlatform> {
    fn create<'a>(&'a self, bytes: u64, tag: &'a Tag) -> Answer<'a, DiskId, PlatformError> {
        Disks::create(&*self.inner, bytes, tag)
    }
    fn remove<'a>(&'a self, disk: &'a DiskId) -> Answer<'a, (), PlatformError> {
        through!(self, "remove a disk", Disks::remove(&*self.inner, disk))
    }
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<DiskId>>, PlatformError> {
        through!(self, "list disks", Disks::list(&*self.inner, which))
    }
}

pub struct OddFleet {
    pub fleet: Arc<FakeFleet>,
    pub live: Arc<FakeLive>,
    pub database: Arc<FakeDatabase>,
    pub strange: Oddity,
}

impl Fleet for Seam<OddFleet> {
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        self.inner.fleet.build_base(release, app, school)
    }
    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        self.inner.fleet.workspace(from)
    }
    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        self.inner.fleet.publish(build)
    }
    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        self.inner.fleet.lease(world, serves)
    }
    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        through!(self, "copy a world", async {
            let strange = *self.inner.strange.lock().unwrap();
            if strange == Some(Strange::NamesTheLiveOne) {
                let database = self.inner.database.machine().await?;
                let id = TestWorldId::new("not-a-copy").unwrap();
                let app = MachineId::new("some-app").unwrap();
                return Ok(TestWorld {
                    id,
                    app,
                    database,
                    beside: None,
                });
            }
            let world = self.inner.fleet.copy_world(copy).await?;
            if strange == Some(Strange::IsOpen) {
                let live = &self.inner.live;
                let rows = live.take_from(&world.database).unwrap();
                live.leave_in(world.database.clone(), rows.with_gate(Gate::Open));
            }
            Ok(world)
        })
    }
    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        self.inner.fleet.free_room()
    }
    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        through!(self, "retire", self.inner.fleet.retire(what))
    }
}

/// The machines, and the database that has to know what is in them.
pub struct FakeSchools(pub Arc<FakePlatform>, pub Arc<FakeDatabase>);

impl SchoolMaker for Seam<FakeSchools> {
    fn make<'a>(
        &'a self,
        release: &'a ReleaseId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, StepError> {
        through!(self, "make a school", async {
            let platform = &*self.inner.0;
            let image = ImageRef::new(format!("school@sha256:{}", "f".repeat(64))).unwrap();
            platform.add_image(&image, Arc::new(PlainApp), Inside::default());
            let network = Networks::create(platform, tag).await?;
            let machine = Machines::create(platform, &image, SIZE, &network, tag).await?;
            platform.arrived(&machine).await?;
            let rows = DatabasePoint::of_the_school(release).unwrap();
            self.inner.1.add_school(machine.clone(), rows);
            Ok(machine)
        })
    }
    fn remove<'a>(&'a self, tag: &'a Tag) -> Answer<'a, (), StepError> {
        through!(self, "remove a school", async {
            let (platform, its) = (&*self.inner.0, Which::MadeBy(tag.clone()));
            for machine in Machines::list(platform, &its).await? {
                Machines::remove(platform, &machine.id).await?;
            }
            for disk in Disks::list(platform, &its).await? {
                Disks::remove(platform, &disk.id).await?;
            }
            for network in Networks::list(platform, &its).await? {
                Networks::remove(platform, &network.id).await?;
            }
            Ok(())
        })
    }
}
