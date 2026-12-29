//! A ledger that can be slow: the program waits for the open operations while others go on.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use yours_core::Answer;
use yours_core::ids::{
    BuildHash, FamilyId, MachineId, OperationId, PersonId, ReleaseId, UpdateId, VersionId,
};
use yours_core::machine::MachineRecord;
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::sharing::{FactoryReport, Open, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};
use yours_testkit::ledger::FakeLedger;

pub struct SlowLedger {
    pub inner: Arc<FakeLedger>,
    /// The answer about the open operations is held back once.
    pub is_slow: AtomicBool,
}

macro_rules! passed_on {
    ($port:ident; $($name:ident($($arg:ident: $kind:ty),*) -> $ok:ty;)*) => {$(
        fn $name<'a>(&'a self, $($arg: $kind),*) -> Answer<'a, $ok, LedgerError> {
            $port::$name(&*self.inner, $($arg),*)
        }
    )*};
}

impl Ledger for SlowLedger {
    passed_on! { Ledger;
        save_machine(machine: &'a MachineRecord) -> ();
        machine(id: &'a MachineId) -> Option<MachineRecord>;
        machines() -> Vec<MachineRecord>;
        save_base(base: &'a Base) -> ();
        base(release: &'a ReleaseId) -> Option<Base>;
        bases() -> Vec<Base>;
        remove_base(release: &'a ReleaseId) -> ();
        save_version(version: &'a VersionRecord) -> ();
        replace_version(was: Option<&'a VersionRecord>, now: &'a VersionRecord) -> ();
        version(id: &'a VersionId) -> Option<VersionRecord>;
        versions() -> Vec<VersionRecord>;
        approve(approval: &'a Approval) -> ();
        take_back(build: &'a BuildHash, at: Time) -> ();
        approval(build: &'a BuildHash) -> Option<Approval>;
        set_sharing(version: &'a VersionId, from: Sharing, to: Sharing) -> ();
        add_shared_wish(wish: &'a SharedWish) -> ();
        shared_wish(family: &'a FamilyId) -> Option<SharedWish>;
        shared_wishes() -> Vec<SharedWish>;
        set_factory_report(family: &'a FamilyId, report: &'a FactoryReport) -> ();
        add_joined(family: &'a FamilyId, person: &'a PersonId) -> ();
        change_open(family: &'a FamilyId, was: Option<&'a Open>, now: &'a Open) -> ();
        save_update(update: &'a UpdateRecord) -> ();
        replace_update(was: Option<&'a UpdateRecord>, now: &'a UpdateRecord) -> ();
        update(id: &'a UpdateId) -> Option<UpdateRecord>;
        updates() -> Vec<UpdateRecord>;
    }
}

impl OperationLog for SlowLedger {
    passed_on! { OperationLog;
        add_operation(operation: &'a Operation) -> ();
        set_step(operation: &'a OperationId, step: usize, state: &'a StepState) -> ();
        set_state(operation: &'a OperationId, state: OperationState) -> ();
        operation(id: &'a OperationId) -> Option<Operation>;
    }

    fn open_operations(&self) -> Answer<'_, Vec<Operation>, LedgerError> {
        Box::pin(async move {
            let answer = self.inner.open_operations().await;
            std::future::poll_fn(|_| match self.is_slow.swap(false, Ordering::Relaxed) {
                true => Poll::Pending,
                false => Poll::Ready(()),
            })
            .await;
            answer
        })
    }
}
