//! What the switch talks to: the fakes, with a place around every call where the program can end.

use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use yours_core::Answer;
use yours_core::formats::release::Migration;
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::operation::StepError;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::live::{
    AccessChange, Gate, LiveRelease, LiveStore, ReleaseState, StoreError, Switch, SwitchError,
};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{PlatformError, Points, Seen, Tag, Which};
use yours_core::ports::router::PageGate;
use yours_core::ports::updates::{OpenYeses, YesNotWritten};
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::{person, school_time};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::gate::FakeGate;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_testkit::updates::FakeOpenYeses;
use yours_updates::copy::PauseLimit;

/// One of the fakes, as the program sees it.
pub struct Seam<T> {
    pub inner: Arc<T>,
    pub places: Arc<Places>,
}

/// The people have waited long enough as soon as a call hangs.
pub struct Limit(pub Arc<Places>);

impl PauseLimit for Limit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.0.note("the time begins");
        Box::pin(poll_fn(|_| {
            if self.0.is_hanging() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        }))
    }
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
    /// The database is away for a moment when the switch asks for everybody. Writing down the yeses asks for
    /// the same before that, so a planned failure would hit that step.
    LosesThePeople,
    /// The plan does not name everyone, and the database says so.
    ForgetsSomebody,
}

pub struct State {
    pub live: Arc<FakeLive>,
    /// The machine that all of this is in.
    pub database: Arc<FakeDatabase>,
    pub strange: Arc<Mutex<Option<Strange>>>,
}

impl State {
    /// Whoever asks a machine that stands still gets no answer.
    fn answers(&self) -> Result<(), StoreError> {
        if self.database.stands_still() {
            let why = "the machine of the live database stands still".to_owned();
            return Err(StoreError::Unknown { why });
        }
        Ok(())
    }
}

impl ReleaseState for Seam<State> {
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        let call = async {
            self.inner.answers()?;
            self.inner.live.live(world).await
        };
        Box::pin(self.places.around("live", call))
    }
    fn gate<'a>(&'a self, world: &'a World) -> Answer<'a, Gate, StoreError> {
        let call = async {
            self.inner.answers()?;
            self.inner.live.gate(world).await
        };
        Box::pin(self.places.around("gate", call))
    }
    fn close_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        let call = async {
            self.inner.answers()?;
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
        let call = async {
            self.inner.answers()?;
            self.inner.live.open_gate(world).await
        };
        Box::pin(self.places.around("let saves in", call))
    }
    fn migrate<'a>(
        &'a self,
        world: &'a World,
        migrations: &'a [Migration],
    ) -> Answer<'a, (), StoreError> {
        let call = async {
            self.inner.answers()?;
            let answer = self.inner.live.migrate(world, migrations).await;
            let mut strange = self.inner.strange.lock().unwrap();
            if strange
                .take_if(|one| *one == Strange::LosesThePeople)
                .is_some()
            {
                let faults = &self.inner.live.faults;
                faults.next(LiveCall::Everyone, LiveFault::Fails);
            }
            answer
        };
        Box::pin(self.places.around("migrate", call))
    }
    fn switch<'a>(&'a self, world: &'a World, switch: &'a Switch) -> Answer<'a, (), SwitchError> {
        let call = async {
            self.inner.answers()?;
            let strange = self.inner.strange.lock().unwrap().take();
            let mut switch = switch.clone();
            if strange == Some(Strange::SomebodyElses) {
                switch.operation = OperationId::new("somebody-elses").unwrap();
            }
            if strange == Some(Strange::ForgetsSomebody) {
                switch.people.pop();
            }
            let answer = self.inner.live.switch(world, &switch).await;
            match strange {
                Some(Strange::SaysOtherRelease) => Err(SwitchError::OtherRelease),
                Some(Strange::SomebodyElses) => {
                    Err(StoreError::Unknown { why: "lost".into() }.into())
                }
                Some(
                    Strange::SomebodyMoves | Strange::LosesThePeople | Strange::ForgetsSomebody,
                )
                | None => answer,
            }
        };
        Box::pin(self.places.around("switch", call))
    }
}

impl LiveDatabase for Seam<FakeDatabase> {
    fn machine(&self) -> Answer<'_, MachineId, PlatformError> {
        self.inner.machine()
    }
    fn stand_still(&self) -> Answer<'_, (), PlatformError> {
        Box::pin(self.places.around("stand still", self.inner.stand_still()))
    }
    fn go_on(&self) -> Answer<'_, (), PlatformError> {
        Box::pin(self.places.around("go on", self.inner.go_on()))
    }
    fn go_back<'a>(&'a self, point: &'a PointId, tag: &'a Tag) -> Answer<'a, (), StepError> {
        let call = self.inner.go_back(point, tag);
        Box::pin(self.places.around("go back", call))
    }
}

impl Points for Seam<FakeDatabase> {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        let call = async {
            assert_eq!(Ok(machine.clone()), self.inner.machine().await);
            self.inner.capture(machine, tag).await
        };
        Box::pin(self.places.around("take a point", call))
    }
    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        let call = self.inner.ready(point);
        Box::pin(self.places.around("point is ready", call))
    }
    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, yours_core::ids::DiskId, PlatformError> {
        self.inner.copy_boot_disk(point, tag)
    }
    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        let call = Points::remove(&*self.inner, point);
        Box::pin(self.places.around("remove the point", call))
    }
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError> {
        let call = Points::list(&*self.inner, which);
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
    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        self.inner.free_room()
    }
    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(self.places.around("retire", self.inner.retire(what)))
    }
}

impl OpenYeses for Seam<FakeOpenYeses> {
    fn write_down(&self) -> Answer<'_, (), YesNotWritten> {
        let call = self.inner.write_down();
        Box::pin(self.places.around("write down yeses", call))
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
        self.places.note("let pages in");
        let live = look(&self.inner.live);
        let saves = run(self.inner.live.gate(&World::Live)).unwrap();
        self.inner.let_in.lock().unwrap().push(LetIn {
            release: live.release,
            saves,
        });
        self.inner.gate.open();
    }
    fn hold_saves(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(
            self.places
                .around("hold saves", self.inner.gate.hold_saves()),
        )
    }
    fn let_saves_go(&self) {
        self.places.note("let saves go");
        self.inner.gate.let_saves_go();
    }
}
