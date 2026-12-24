//! What the program talks to: the fakes, with a place around every call where the program can end, and a ledger
//! that can fail at any call.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::Poll;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::formats::release::AppSource;
use yours_core::ids::{
    BuildHash, FamilyId, MachineId, OperationId, PersonId, PointId, ReleaseId, UpdateId, VersionId,
};
use yours_core::lease::Lease;
use yours_core::machine::MachineRecord;
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::ports::fleet::{Fleet, FleetError, NewBuild, Retire, TestWorld, WorldCopy};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::sharing::{Factory, FactoryNotNow};
use yours_core::ports::versions::{CheckError, CheckRun, Checks};
use yours_core::serves::{Serves, World};
use yours_core::sharing::{FactoryReport, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};
use yours_testkit::answers::FakeChecks;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::ledger::FakeLedger;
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

/// How the ledger behaves in one program.
#[derive(Default)]
pub struct Paper {
    pub trouble: Option<Trouble>,
    pub calls: AtomicUsize,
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
                through!($around self, stringify!($name), $port::$name(&*self.inner, $($arg),*))
            })*
        }
    };
    (ledger $self:ident, $name:expr, $call:expr) => { Box::pin($self.write($name, $call)) };
    (place $self:ident, $name:expr, $call:expr) => { Box::pin($self.places.around($name, $call)) };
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
    save_update(update: &'a UpdateRecord) -> (), LedgerError;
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
    retire(what: &'a Retire) -> (), FleetError;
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
