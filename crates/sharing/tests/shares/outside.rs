//! What the program talks to: the fakes, with a place around every call where the program can end, and a ledger
//! that can fail at any call.

use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Role};
use yours_core::formats::check::Check;
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::formats::release::{AppSource, Migration};
use yours_core::ids::{
    BuildHash, ExtraKey, FamilyId, JobId, MachineId, OperationId, PersonId, PointId, ReleaseId,
    SaveStep, UpdateId, VersionId,
};
use yours_core::lease::Lease;
use yours_core::machine::MachineRecord;
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, Job, LiveRelease, LiveStore, ReleaseState, Saved,
    Session, StoreError, Switch, SwitchError,
};
use yours_core::ports::sharing::{Factory, FactoryNotNow};
use yours_core::ports::versions::{CheckError, CheckRun, Checks};
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_core::sharing::{FactoryReport, Open, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};
use yours_testkit::answers::FakeChecks;
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::places::Places;
use yours_testkit::sharing::FakeFactory;
use yours_testkit::system::FakeClock;

/// One call to the ledger fails.
#[derive(Debug, Clone, Copy)]
pub struct Trouble {
    /// The first call is 1.
    pub at: usize,
    /// It says that it failed, but it was done.
    pub is_done: bool,
}

type Act = Box<dyn FnOnce() + Send>;

/// How the ledger behaves in one program, and what others do meanwhile.
#[derive(Default)]
pub struct Paper {
    pub trouble: Option<Trouble>,
    pub calls: AtomicUsize,
    /// Calls to all ports.
    all: AtomicUsize,
    acts: Mutex<BTreeMap<usize, Act>>,
}

impl Paper {
    pub fn with(trouble: Option<Trouble>) -> Self {
        Self {
            trouble,
            ..Self::default()
        }
    }

    /// Something happens just before this call to a port. The first call is 1.
    pub fn before(number: usize, act: impl FnOnce() + Send + 'static) -> Self {
        let act: Act = Box::new(act);
        Self {
            acts: Mutex::new([(number, act)].into()),
            ..Self::default()
        }
    }

    pub fn has_acted(&self) -> bool {
        self.acts.lock().unwrap().is_empty()
    }

    fn next_call(&self) {
        let number = self.all.fetch_add(1, Ordering::Relaxed) + 1;
        let act = self.acts.lock().unwrap().remove(&number);
        if let Some(act) = act {
            act();
        }
    }
}

/// One of the fakes, as the program sees it.
pub struct Seam<T> {
    pub inner: Arc<T>,
    pub places: Arc<Places>,
    pub paper: Arc<Paper>,
}

impl<T> Seam<T> {
    /// A call to the ledger. A failure that is planned for it can come before it or after it.
    async fn write<O>(
        &self,
        name: &str,
        call: impl Future<Output = Result<O, LedgerError>>,
    ) -> Result<O, LedgerError> {
        let number = self.paper.calls.fetch_add(1, Ordering::Relaxed) + 1;
        let trouble = self.paper.trouble.filter(|trouble| trouble.at == number);
        let failed = || LedgerError::Failed {
            why: format!("planned for {name}"),
        };
        let call = async {
            match trouble {
                None => call.await,
                Some(Trouble { is_done: false, .. }) => Err(failed()),
                Some(Trouble { is_done: true, .. }) => {
                    call.await?;
                    Err(failed())
                }
            }
        };
        self.places.around(name, call).await
    }
}

macro_rules! through {
    ($port:ident for $inner:ty, $around:ident { $($name:ident($($arg:ident: $type:ty),*) -> $ok:ty, $error:ty;)* }) => {
        impl $port for Seam<$inner> {
            $(fn $name<'a>(&'a self, $($arg: $type),*) -> Answer<'a, $ok, $error> {
                Box::pin(async move {
                    self.paper.next_call();
                    through!($around self, stringify!($name), $port::$name(&*self.inner, $($arg),*)).await
                })
            })*
        }
    };
    (ledger $self:ident, $name:expr, $call:expr) => { $self.write($name, $call) };
    (place $self:ident, $name:expr, $call:expr) => { $self.places.around($name, $call) };
}

through!(Ledger for FakeLedger, ledger {
    save_machine(machine: &'a MachineRecord) -> (), LedgerError;
    machine(id: &'a MachineId) -> Option<MachineRecord>, LedgerError;
    machines() -> Vec<MachineRecord>, LedgerError;
    save_base(base: &'a Base) -> (), LedgerError;
    base(release: &'a ReleaseId) -> Option<Base>, LedgerError;
    bases() -> Vec<Base>, LedgerError;
    remove_base(release: &'a ReleaseId) -> (), LedgerError;
    save_version(version: &'a VersionRecord) -> (), LedgerError;
    replace_version(was: Option<&'a VersionRecord>, now: &'a VersionRecord) -> (), LedgerError;
    version(id: &'a VersionId) -> Option<VersionRecord>, LedgerError;
    versions() -> Vec<VersionRecord>, LedgerError;
    approve(approval: &'a Approval) -> (), LedgerError;
    take_back(build: &'a BuildHash, at: Time) -> (), LedgerError;
    approval(build: &'a BuildHash) -> Option<Approval>, LedgerError;
    set_sharing(version: &'a VersionId, from: Sharing, to: Sharing) -> (), LedgerError;
    add_shared_wish(wish: &'a SharedWish) -> (), LedgerError;
    shared_wish(family: &'a FamilyId) -> Option<SharedWish>, LedgerError;
    shared_wishes() -> Vec<SharedWish>, LedgerError;
    set_factory_report(family: &'a FamilyId, report: &'a FactoryReport) -> (), LedgerError;
    add_joined(family: &'a FamilyId, person: &'a PersonId) -> (), LedgerError;
    change_open(family: &'a FamilyId, was: Option<&'a Open>, now: &'a Open) -> (), LedgerError;
    save_update(update: &'a UpdateRecord) -> (), LedgerError;
    replace_update(was: Option<&'a UpdateRecord>, now: &'a UpdateRecord) -> (), LedgerError;
    update(id: &'a UpdateId) -> Option<UpdateRecord>, LedgerError;
    updates() -> Vec<UpdateRecord>, LedgerError;
});

through!(OperationLog for FakeLedger, ledger {
    add_operation(operation: &'a Operation) -> (), LedgerError;
    set_step(operation: &'a OperationId, step: usize, state: &'a StepState) -> (), LedgerError;
    set_state(operation: &'a OperationId, state: OperationState) -> (), LedgerError;
    operation(id: &'a OperationId) -> Option<Operation>, LedgerError;
    open_operations() -> Vec<Operation>, LedgerError;
});

through!(Fleet for FakeFleet, place {
    build_base(release: &'a ReleaseId, app: &'a AppSource, school: &'a PointId) -> PointId, FleetError;
    workspace(from: &'a PointId) -> Lease, FleetError;
    publish(build: &'a NewBuild) -> PointId, FleetError;
    lease(world: &'a World, serves: &'a Serves) -> Lease, FleetError;
    copy_world(copy: &'a WorldCopy) -> TestWorld, FleetError;
    free_room() -> FreeRoom, FleetError;
    retire(what: &'a Retire) -> (), FleetError;
});

through!(Connections for FakeConnections, place {
    connect(world: &'a World, machine: &'a MachineId) -> (), StoreError;
    disconnect(world: &'a World) -> (), StoreError;
});

through!(LiveStore for FakeLive, place {
    read(from: &'a Arrived, read: &'a Read, now: Time) -> Value, DataError;
    save(from: &'a Arrived, step: SaveStep, write: &'a Write, now: Time) -> Saved, DataError;
    read_v2(from: &'a Arrived, read: &'a class_app_v2::Read, now: Time) -> Value, DataError;
    save_v2(from: &'a Arrived, step: SaveStep, write: &'a class_app_v2::Write, now: Time) -> Saved, DataError;
    record(world: &'a World, person: &'a PersonId, record: &'a ExtraRef) -> Option<Value>, StoreError;
    records(world: &'a World, person: &'a PersonId, family: &'a FamilyId) -> Vec<ExtraKey>, StoreError;
    role(world: &'a World, person: &'a PersonId) -> Option<Role>, StoreError;
    access(world: &'a World, person: &'a PersonId) -> Option<PersonAccess>, StoreError;
    everyone(world: &'a World) -> Vec<(PersonId, PersonAccess)>, StoreError;
    change_access(world: &'a World, person: &'a PersonId, change: &'a AccessChange, now: Time) -> PersonAccess, ChangeError;
    add_session(session: &'a Session) -> (), StoreError;
    session(key: &'a Secret<String>, now: Time) -> Option<Session>, StoreError;
    end_session(key: &'a Secret<String>) -> (), StoreError;
    add_job(job: &'a Job) -> (), StoreError;
    waiting_jobs() -> Vec<Job>, StoreError;
    finish_job(job: &'a JobId) -> (), StoreError;
});

through!(ReleaseState for FakeLive, place {
    live(world: &'a World) -> LiveRelease, StoreError;
    gate(world: &'a World) -> Gate, StoreError;
    close_gate(world: &'a World) -> (), StoreError;
    open_gate(world: &'a World) -> (), StoreError;
    migrate(world: &'a World, migrations: &'a [Migration]) -> (), StoreError;
    switch(world: &'a World, switch: &'a Switch) -> (), SwitchError;
});

through!(Factory for FakeFactory, place {
    inspect(version: &'a VersionRecord) -> FactoryReport, FactoryNotNow;
});

/// The checks, and one run that takes 1,000 seconds.
pub struct Runs {
    pub inner: FakeChecks,
    pub clock: Arc<FakeClock>,
    pub is_slow: Arc<AtomicBool>,
}

impl Checks for Seam<Runs> {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        let call = async move {
            if self.inner.is_slow.swap(false, Ordering::Relaxed) {
                let mut left = 100;
                std::future::poll_fn(|context| {
                    self.inner.clock.pass(10);
                    context.waker().wake_by_ref();
                    left -= 1;
                    if left > 0 {
                        Poll::Pending
                    } else {
                        Poll::Ready(())
                    }
                })
                .await;
            }
            self.inner.inner.run(check, wish, world).await
        };
        Box::pin(self.places.around("run a check", call))
    }
}
