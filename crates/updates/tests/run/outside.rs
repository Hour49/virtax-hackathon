//! What the run talks to: the fakes, with a place around every call where the program can end.

use std::collections::BTreeSet;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Role};
use yours_core::formats::check::Check;
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{
    BuildHash, DiskId, FamilyId, JobId, MachineId, OperationId, PersonId, PointId, ReleaseId,
    SaveStep, TestWorldId, UpdateId, VersionId,
};
use yours_core::lease::Lease;
use yours_core::machine::MachineRecord;
use yours_core::operation::{Operation, OperationState, StepError, StepState};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::guest::PageRequest;
use yours_core::ports::kept_pages::{KeptPages, KeptPagesError, SideBySide};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, Job, LiveRelease, LiveStore, ReleaseState, Saved,
    Session, StoreError, Switch, SwitchError,
};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{
    Disks, Machines, Networks, PlatformError, Points, Seen, Tag, Which,
};
use yours_core::ports::router::PageGate;
use yours_core::ports::updates::{
    BuildAgain, BuiltAgain, Compared, FourWay, Itself, NewRelease, NoBuild, OldWithNew, OnePerson,
    OpenYeses, RecordsOfPeople, TryOrder, Twice, Worlds, YesNotWritten,
};
use yours_core::ports::versions::{
    CheckError, CheckRun, Checks, Observation, Observations, VisitError,
};
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_core::sharing::{FactoryReport, Open, SharedWish};
use yours_core::time::Time;
use yours_core::version::{
    Approval, Base, OldVersionSafety, Sharing, UpdateRecord, Verdict, VersionRecord,
};
use yours_testkit::answers::FakeApp;
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, SIZE};
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{DatabasePoint, FakeLive};
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::places::Places;
use yours_testkit::platform::FakePlatform;
use yours_testkit::system::FakeClock;
use yours_testkit::updates::FakeOpenYeses;
use yours_updates::copy::{PauseLimit, SchoolMaker};

/// Runs a call until it is done, or until the program has ended in it. The fakes never wait by
/// themselves, but what runs side by side can want to be polled again.
pub fn until_it_ends<T>(call: impl Future<Output = T>) -> Option<T> {
    let mut call = pin!(call);
    let mut context = Context::from_waker(Waker::noop());
    (0..50).find_map(|_| match call.as_mut().poll(&mut context) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    })
}

/// One of the fakes, as the program sees it.
pub struct Seam<T: ?Sized> {
    pub inner: Arc<T>,
    pub places: Arc<Places>,
}

/// Every method goes through a place with its own name. A `plain` one has none: nothing changes in it,
/// so an end there is the same as an end at the next place.
macro_rules! through {
    ($port:ident for $inner:ty { $($(#[$plain:ident])? $name:ident($($arg:ident: $type:ty),*) -> $ok:ty, $error:ty;)* }) => {
        impl $port for Seam<$inner> {
            $(fn $name<'a>(&'a self, $($arg: $type),*) -> Answer<'a, $ok, $error> {
                through!(@ $($plain)? self, stringify!($name), $port::$name(&*self.inner, $($arg),*))
            })*
        }
    };
    (@ plain $self:ident, $name:expr, $call:expr) => { $call };
    (@ $self:ident, $name:expr, $call:expr) => { Box::pin($self.places.around($name, $call)) };
}

through!(LiveStore for FakeLive {
    #[plain] read(from: &'a Arrived, read: &'a Read, now: Time) -> serde_json::Value, DataError;
    #[plain] save(from: &'a Arrived, step: SaveStep, write: &'a Write, now: Time) -> Saved, DataError;
    #[plain] read_v2(from: &'a Arrived, read: &'a Read, now: Time) -> serde_json::Value, DataError;
    #[plain] save_v2(from: &'a Arrived, step: SaveStep, write: &'a yours_core::formats::class_app_v2::Write, now: Time) -> Saved, DataError;
    #[plain] record(world: &'a World, person: &'a PersonId, record: &'a ExtraRef) -> Option<serde_json::Value>, StoreError;
    #[plain] records(world: &'a World, person: &'a PersonId, family: &'a yours_core::ids::FamilyId) -> Vec<yours_core::ids::ExtraKey>, StoreError;
    #[plain] role(world: &'a World, person: &'a PersonId) -> Option<Role>, StoreError;
    #[plain] access(world: &'a World, person: &'a PersonId) -> Option<PersonAccess>, StoreError;
    #[plain] everyone(world: &'a World) -> Vec<(PersonId, PersonAccess)>, StoreError;
    change_access(world: &'a World, person: &'a PersonId, change: &'a AccessChange, now: Time) -> PersonAccess, ChangeError;
    #[plain] add_session(session: &'a Session) -> (), StoreError;
    #[plain] session(key: &'a Secret<String>, now: Time) -> Option<Session>, StoreError;
    #[plain] end_session(key: &'a Secret<String>) -> (), StoreError;
    #[plain] add_job(job: &'a Job) -> (), StoreError;
    #[plain] waiting_jobs() -> Vec<Job>, StoreError;
    #[plain] finish_job(job: &'a JobId) -> (), StoreError;
});

through!(ReleaseState for FakeLive {
    live(world: &'a World) -> LiveRelease, StoreError;
    #[plain] gate(world: &'a World) -> Gate, StoreError;
    close_gate(world: &'a World) -> (), StoreError;
    open_gate(world: &'a World) -> (), StoreError;
    migrate(world: &'a World, migrations: &'a [Migration]) -> (), StoreError;
    switch(world: &'a World, switch: &'a Switch) -> (), SwitchError;
});

through!(LiveDatabase for FakeDatabase {
    #[plain] machine() -> MachineId, PlatformError;
    stand_still() -> (), PlatformError;
    go_on() -> (), PlatformError;
    go_back(point: &'a PointId, tag: &'a Tag) -> (), StepError;
});

through!(Points for FakeDatabase {
    capture(machine: &'a MachineId, tag: &'a Tag) -> PointId, PlatformError;
    ready(point: &'a PointId) -> (), PlatformError;
    #[plain] copy_boot_disk(point: &'a PointId, tag: &'a Tag) -> DiskId, PlatformError;
    remove(point: &'a PointId) -> (), PlatformError;
    #[plain] list(which: &'a Which) -> Vec<Seen<PointId>>, PlatformError;
});

through!(Fleet for FakeFleet {
    build_base(release: &'a ReleaseId, app: &'a AppSource, school: &'a PointId) -> PointId, FleetError;
    workspace(from: &'a PointId) -> Lease, FleetError;
    publish(build: &'a NewBuild) -> PointId, FleetError;
    lease(world: &'a World, serves: &'a Serves) -> Lease, FleetError;
    copy_world(copy: &'a WorldCopy) -> TestWorld, FleetError;
    free_room() -> FreeRoom, FleetError;
    retire(what: &'a Retire) -> (), FleetError;
});

through!(Connections for FakeConnections {
    connect(world: &'a World, machine: &'a MachineId) -> (), StoreError;
    disconnect(world: &'a World) -> (), StoreError;
});

through!(OperationLog for FakeLedger {
    #[plain] add_operation(operation: &'a Operation) -> (), LedgerError;
    #[plain] set_step(operation: &'a OperationId, step: usize, state: &'a StepState) -> (), LedgerError;
    #[plain] set_state(operation: &'a OperationId, state: OperationState) -> (), LedgerError;
    #[plain] operation(id: &'a OperationId) -> Option<Operation>, LedgerError;
    #[plain] open_operations() -> Vec<Operation>, LedgerError;
});

through!(Ledger for FakeLedger {
    #[plain] save_machine(machine: &'a MachineRecord) -> (), LedgerError;
    #[plain] machine(id: &'a MachineId) -> Option<MachineRecord>, LedgerError;
    #[plain] machines() -> Vec<MachineRecord>, LedgerError;
    #[plain] save_base(base: &'a Base) -> (), LedgerError;
    #[plain] base(release: &'a ReleaseId) -> Option<Base>, LedgerError;
    #[plain] bases() -> Vec<Base>, LedgerError;
    #[plain] remove_base(release: &'a ReleaseId) -> (), LedgerError;
    save_version(version: &'a VersionRecord) -> (), LedgerError;
    replace_version(was: Option<&'a VersionRecord>, now: &'a VersionRecord) -> (), LedgerError;
    #[plain] version(id: &'a VersionId) -> Option<VersionRecord>, LedgerError;
    #[plain] versions() -> Vec<VersionRecord>, LedgerError;
    #[plain] approve(approval: &'a Approval) -> (), LedgerError;
    #[plain] take_back(build: &'a BuildHash, at: Time) -> (), LedgerError;
    #[plain] approval(build: &'a BuildHash) -> Option<Approval>, LedgerError;
    set_sharing(version: &'a VersionId, from: Sharing, to: Sharing) -> (), LedgerError;
    add_shared_wish(wish: &'a SharedWish) -> (), LedgerError;
    shared_wish(family: &'a FamilyId) -> Option<SharedWish>, LedgerError;
    shared_wishes() -> Vec<SharedWish>, LedgerError;
    set_factory_report(family: &'a FamilyId, report: &'a FactoryReport) -> (), LedgerError;
    add_joined(family: &'a FamilyId, person: &'a PersonId) -> (), LedgerError;
    change_open(family: &'a FamilyId, was: Option<&'a Open>, now: &'a Open) -> (), LedgerError;
    save_update(update: &'a UpdateRecord) -> (), LedgerError;
    replace_update(was: Option<&'a UpdateRecord>, now: &'a UpdateRecord) -> (), LedgerError;
    #[plain] update(id: &'a UpdateId) -> Option<UpdateRecord>, LedgerError;
    #[plain] updates() -> Vec<UpdateRecord>, LedgerError;
});

through!(BuildAgain for dyn BuildAgain {
    one_try(order: &'a TryOrder) -> BuiltAgain, NoBuild;
});

through!(Checks for dyn Checks {
    run(check: &'a Check, wish: Option<&'a FamilyId>, world: &'a TestWorld) -> CheckRun, CheckError;
});

impl FourWay for Seam<dyn FourWay> {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(self.places.around("compare", self.inner.compare(worlds)))
    }
    fn people<'a>(&'a self, release: &'a NewRelease) -> Answer<'a, BTreeSet<PersonId>, CheckError> {
        Box::pin(self.places.around("people", self.inner.people(release)))
    }
    fn with_itself<'a>(&'a self, twice: &'a Twice<'a>) -> Answer<'a, Itself, CheckError> {
        let answer = self.inner.with_itself(twice);
        Box::pin(self.places.around("with_itself", answer))
    }
}

through!(RecordsOfPeople for dyn RecordsOfPeople {
    are_found(one: &'a OnePerson<'a>) -> Verdict, CheckError;
});

through!(Observations for FakeApp {
    visit(machine: &'a MachineId, person: &'a PersonId, request: &'a PageRequest) -> Observation, VisitError;
    #[plain] record(world: &'a TestWorldId, person: &'a PersonId, record: &'a ExtraRef) -> Option<serde_json::Value>, StoreError;
});

through!(OldWithNew for dyn OldWithNew {
    test(update: &'a UpdateId, old: &'a VersionRecord, release: &'a NewRelease) -> Option<OldVersionSafety>, CheckError;
});

through!(KeptPages for FakeKeptPages {
    keep(pages: &'a SideBySide) -> (), KeptPagesError;
    #[plain] kept(update: &'a UpdateId, version: &'a VersionId) -> Option<SideBySide>, KeptPagesError;
    remove(update: &'a UpdateId) -> (), KeptPagesError;
});

through!(OpenYeses for FakeOpenYeses {
    write_down() -> (), YesNotWritten;
});

/// What somebody does in the last moment before the pages are held.
type LastMoment = Box<dyn FnOnce(&FakeLive) + Send>;

/// Whether pages were held, and what the first one found that was let in.
pub struct Pages {
    pub gate: FakeGate,
    pub live: Arc<FakeLive>,
    pub let_in: Mutex<Vec<(ReleaseId, Gate)>>,
    pub last_moment: Mutex<Option<LastMoment>>,
}

impl PageGate for Seam<Pages> {
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.places.around("hold pages", async {
            if let Some(happens) = self.inner.last_moment.lock().unwrap().take() {
                happens(&self.inner.live);
            }
            self.inner.gate.close().await;
        }))
    }
    fn open(&self) {
        self.places.note("let pages in");
        // Our own look. A failure that was planned for the program is not ours.
        let rows = self.inner.live.point(&World::Live).unwrap();
        let let_in = (rows.release().clone(), rows.gate());
        self.inner.let_in.lock().unwrap().push(let_in);
        self.inner.gate.open();
    }
    fn hold_saves(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        let holds = self.inner.gate.hold_saves();
        Box::pin(self.places.around("hold saves", holds))
    }
    fn let_saves_go(&self) {
        self.places.note("let saves go");
        self.inner.gate.let_saves_go();
    }
}

/// Nobody waits too long: no call hangs in these tests unless the program ends.
pub struct NoLimit;

impl PauseLimit for NoLimit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(std::future::pending())
    }
}

/// Of the switch: the people have waited long enough as soon as a call hangs.
pub struct Limit(pub Arc<Places>);

impl PauseLimit for Limit {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(poll_fn(|_| {
            if self.0.is_hanging() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        }))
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
        Box::pin(self.places.around("make a school", async {
            let platform = &*self.inner.0;
            let image = ImageRef::new(format!("school@sha256:{}", "f".repeat(64))).unwrap();
            platform.add_image(&image, Arc::new(PlainApp), Inside::default());
            let network = Networks::create(platform, tag).await?;
            let machine = Machines::create(platform, &image, SIZE, &network, tag).await?;
            platform.arrived(&machine).await?;
            let rows = DatabasePoint::of_the_school(release).unwrap();
            self.inner.1.add_school(machine.clone(), rows);
            Ok(machine)
        }))
    }
    fn remove<'a>(&'a self, tag: &'a Tag) -> Answer<'a, (), StepError> {
        Box::pin(self.places.around("remove a school", async {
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
        }))
    }
}

/// Is this check slow in this world? The answer is how many pages it opens there, each in 29 seconds.
type Slowness = Box<dyn Fn(Option<&FamilyId>, &TestWorld) -> Option<u64> + Send + Sync>;

/// Each page is there just before the limit for one page, so nobody can call it silent. Then the check ends as always.
pub struct SlowChecks {
    pub inner: Arc<dyn Checks>,
    pub clock: Arc<FakeClock>,
    pub slowness: Slowness,
    /// How many pages each slow run has opened.
    pub opened: Arc<Mutex<Vec<u64>>>,
}

pub const SLOW_PAGE: u64 = 29;

impl Checks for SlowChecks {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            let pages = (self.slowness)(wish, world).unwrap_or(0);
            if pages > 0 {
                self.opened.lock().unwrap().push(0);
            }
            for _ in 0..pages {
                self.clock.pass(SLOW_PAGE);
                *self.opened.lock().unwrap().last_mut().unwrap() += 1;
                let mut has_waited = false;
                poll_fn(|context| {
                    if std::mem::replace(&mut has_waited, true) {
                        return Poll::Ready(());
                    }
                    context.waker().wake_by_ref();
                    Poll::Pending
                })
                .await;
            }
            self.inner.run(check, wish, world).await
        })
    }
}
