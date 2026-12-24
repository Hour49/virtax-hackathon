//! What the switch talks to: the fakes, with a place around every call where the program can end.

use std::collections::BTreeMap;
use std::future::{Future, pending};
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::release::Migration;
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::operation::{Go, Hook, Moment, StepError};
use yours_core::ports::fleet::{Fleet, FleetError, NewBuild, Retire, TestWorld, WorldCopy};
use yours_core::ports::live::{
    AccessChange, Gate, LiveRelease, LiveStore, ReleaseState, StoreError, Switch, SwitchError,
};
use yours_core::ports::platform::{PlatformError, Points, Seen, Tag, Which};
use yours_core::ports::router::PageGate;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::{person, school_time};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::gate::FakeGate;
use yours_testkit::live::{DatabasePoint, FakeLive};
use yours_testkit::platform::FakePlatform;
use yours_testkit::run;
use yours_updates::switch::LiveDatabase;

/// The places where the program can end, in the order in which it comes to them.
#[derive(Default)]
pub struct Places {
    /// It ends at this one. The first is 1.
    pub ends_at: Option<usize>,
    passed: AtomicUsize,
    /// The names of the calls, in order.
    pub calls: Mutex<Vec<String>>,
}

impl Places {
    pub fn ending_at(place: usize) -> Self {
        Self {
            ends_at: Some(place),
            ..Self::default()
        }
    }

    pub fn passed(&self) -> usize {
        self.passed.load(Ordering::Relaxed)
    }

    fn is_the_end(&self) -> bool {
        let place = self.passed.fetch_add(1, Ordering::Relaxed) + 1;
        self.ends_at.is_some_and(|end| place >= end)
    }

    /// The program can end before the call, and after it without having heard the answer.
    async fn around<T>(&self, name: &str, call: impl Future<Output = T>) -> T {
        if self.is_the_end() {
            pending::<()>().await;
        }
        self.calls.lock().unwrap().push(name.to_owned());
        let answer = call.await;
        if self.is_the_end() {
            pending::<()>().await;
        }
        answer
    }
}

/// Between the ledger and the steps.
impl Hook for Places {
    fn at(&self, _: &Moment<'_>) -> Go {
        if self.is_the_end() { Go::Stop } else { Go::On }
    }
}

/// One of the fakes, as the program sees it.
pub struct Seam<T> {
    pub inner: Arc<T>,
    pub places: Arc<Places>,
}

/// Our own look. A failure that was planned for the program is not ours.
fn look(live: &FakeLive) -> LiveRelease {
    loop {
        if let Ok(live) = run(live.live(&World::Live)) {
            return live;
        }
    }
}

/// What a switch does besides working.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strange {
    /// The answer is that another release is live, although this very switch has just happened. An
    /// adapter that sends a lost request again gets it.
    SaysOtherRelease,
    /// Somebody else's switch to the same release came first, and ours gets no answer.
    SomebodyElses,
    /// "pupil-1" goes back to the main app when the pages are held and saving is not paused yet.
    /// Our own pages on `manage` don't wait at the router's gate.
    SomebodyMoves,
}

pub struct State {
    pub live: Arc<FakeLive>,
    pub strange: Arc<Mutex<Option<Strange>>>,
}

impl ReleaseState for Seam<State> {
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        Box::pin(self.places.around("live", self.inner.live.live(world)))
    }
    fn gate<'a>(&'a self, world: &'a World) -> Answer<'a, Gate, StoreError> {
        Box::pin(self.places.around("gate", self.inner.live.gate(world)))
    }
    fn close_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        let call = async {
            let strange = *self.inner.strange.lock().unwrap();
            if strange == Some(Strange::SomebodyMoves) {
                let (live, who) = (&self.inner.live, person("pupil-1"));
                let main = AccessChange::MoveTo(AppVersion::Main);
                let moved = live.change_access(world, &who, &main, school_time());
                moved.await.unwrap();
            }
            self.inner.live.close_gate(world).await
        };
        Box::pin(self.places.around("pause saves", call))
    }
    fn open_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        let call = self.inner.live.open_gate(world);
        Box::pin(self.places.around("let saves in", call))
    }
    fn migrate<'a>(
        &'a self,
        world: &'a World,
        migrations: &'a [Migration],
    ) -> Answer<'a, (), StoreError> {
        let call = self.inner.live.migrate(world, migrations);
        Box::pin(self.places.around("migrate", call))
    }
    fn switch<'a>(&'a self, world: &'a World, switch: &'a Switch) -> Answer<'a, (), SwitchError> {
        let call = async {
            let strange = self.inner.strange.lock().unwrap().take();
            let mut switch = switch.clone();
            if strange == Some(Strange::SomebodyElses) {
                switch.operation = OperationId::new("somebody-elses").unwrap();
            }
            let answer = self.inner.live.switch(world, &switch).await;
            match strange {
                Some(Strange::SaysOtherRelease) => Err(SwitchError::OtherRelease),
                Some(Strange::SomebodyElses) => {
                    Err(StoreError::Unknown { why: "lost".into() }.into())
                }
                Some(Strange::SomebodyMoves) | None => answer,
            }
        };
        Box::pin(self.places.around("switch", call))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackFault {
    Fails,
    Lost,
    LostButDone,
}

/// The machine of the live database, and its points. A point holds the rows of the moment when it is
/// ready: until then, saves still get into it. That is what the first live test showed.
pub struct FakeDatabase {
    pub platform: Arc<FakePlatform>,
    pub live: Arc<FakeLive>,
    pub machine: MachineId,
    /// The switch that must not be undone.
    pub switch: OperationId,
    pub rows: Mutex<BTreeMap<PointId, DatabasePoint>>,
    pub fault: Mutex<Option<BackFault>>,
    pub times: AtomicUsize,
}

impl FakeDatabase {
    async fn replace(&self, point: &PointId) -> Result<(), StepError> {
        let world = World::Live;
        let live = look(&self.live);
        assert_ne!(
            live.last_switch.as_ref(),
            Some(&self.switch),
            "it goes back after the switch"
        );
        self.platform.ready(point).await?;
        let rows = self.rows.lock().unwrap().get(point).cloned();
        // Nobody waited until it was ready, so it has what was changed since.
        let rows = rows.unwrap_or_else(|| self.live.point(&world).unwrap());
        self.live.start_from(&rows, world.clone());
        let gate = self.live.gate(&world).await.unwrap();
        assert_eq!(gate, Gate::Closed, "the point was taken before the pause");
        self.times.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

impl LiveDatabase for Seam<FakeDatabase> {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        Box::pin(async { Ok(self.inner.machine.clone()) })
    }
    fn go_back<'a>(&'a self, point: &'a PointId, _: &'a Tag) -> Answer<'a, (), StepError> {
        Box::pin(self.places.around("go back", async {
            let fault = self.inner.fault.lock().unwrap().take();
            let lost = StepError::Unknown { why: "lost".into() };
            match fault {
                Some(BackFault::Fails) => return Err(StepError::Failed { why: "no".into() }),
                Some(BackFault::Lost) => return Err(lost),
                None | Some(BackFault::LostButDone) => self.inner.replace(point).await?,
            }
            fault.map_or(Ok(()), |_| Err(lost))
        }))
    }
}

impl Points for Seam<FakeDatabase> {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        assert_eq!(*machine, self.inner.machine, "a point of another machine");
        let call = self.inner.platform.capture(machine, tag);
        Box::pin(self.places.around("take a point", call))
    }
    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(self.places.around("point is ready", async {
            self.inner.platform.ready(point).await?;
            let mut rows = self.inner.rows.lock().unwrap();
            let now = || self.inner.live.point(&World::Live).unwrap();
            rows.entry(point.clone()).or_insert_with(now);
            Ok(())
        }))
    }
    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, yours_core::ids::DiskId, PlatformError> {
        self.inner.platform.copy_boot_disk(point, tag)
    }
    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        let call = Points::remove(&*self.inner.platform, point);
        Box::pin(self.places.around("remove the point", call))
    }
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError> {
        let call = Points::list(&*self.inner.platform, which);
        Box::pin(self.places.around("list points", call))
    }
}

impl Fleet for Seam<FakeFleet> {
    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a yours_core::formats::release::AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        self.inner.build_base(release, app, school)
    }
    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        self.inner.workspace(from)
    }
    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        self.inner.publish(build)
    }
    fn lease<'a>(
        &'a self,
        world: &'a World,
        serves: &'a yours_core::serves::Serves,
    ) -> Answer<'a, Lease, FleetError> {
        Box::pin(self.places.around("lease", self.inner.lease(world, serves)))
    }
    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        self.inner.copy_world(copy)
    }
    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(self.places.around("retire", self.inner.retire(what)))
    }
}

/// What somebody finds whose page waited at the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetIn {
    pub release: ReleaseId,
    pub saves: Gate,
}

pub struct Pages {
    pub gate: FakeGate,
    pub live: Arc<FakeLive>,
    pub let_in: Mutex<Vec<LetIn>>,
}

impl PageGate for Seam<Pages> {
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.places.around("hold pages", self.inner.gate.close()))
    }
    fn open(&self) {
        self.places
            .calls
            .lock()
            .unwrap()
            .push("let pages in".into());
        let live = look(&self.inner.live);
        let saves = run(self.inner.live.gate(&World::Live)).unwrap();
        self.inner.let_in.lock().unwrap().push(LetIn {
            release: live.release,
            saves,
        });
        self.inner.gate.open();
    }
}
