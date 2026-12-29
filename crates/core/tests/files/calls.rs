//! The ledger, and one call of it fails. `FakeLedger::faults` can only let the next one fail. The tests of the update
//! use this too.

use std::sync::atomic::{AtomicUsize, Ordering};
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

/// A walk that goes round in a circle would keep a test here for ever.
const MOST: usize = 10_000;

pub struct Calls {
    ledger: FakeLedger,
    so_far: AtomicUsize,
    fails: usize,
}

impl Calls {
    /// `fails` is the call that fails, and the first is 1. 0: none does.
    pub fn new(ledger: FakeLedger, fails: usize) -> Self {
        let so_far = AtomicUsize::new(0);
        Self {
            ledger,
            so_far,
            fails,
        }
    }

    /// `false`: there were fewer calls than that.
    pub fn has_failed(&self) -> bool {
        self.fails > 0 && self.so_far.load(Ordering::Relaxed) >= self.fails
    }

    fn one_more(&self) -> Result<(), LedgerError> {
        let number = self.so_far.fetch_add(1, Ordering::Relaxed) + 1;
        assert!(number < MOST, "it does not end");
        if number == self.fails {
            let why = "a planned failure".to_owned();
            return Err(LedgerError::Failed { why });
        }
        Ok(())
    }
}

macro_rules! through {
    ($port:ident { $($name:ident($($arg:ident: $type:ty),*) -> $ok:ty;)* }) => {
        impl $port for Calls {
            $(fn $name<'a>(&'a self, $($arg: $type),*) -> Answer<'a, $ok, LedgerError> {
                Box::pin(async move {
                    self.one_more()?;
                    $port::$name(&self.ledger, $($arg),*).await
                })
            })*
        }
    };
}

through!(OperationLog {
    add_operation(operation: &'a Operation) -> ();
    set_step(operation: &'a OperationId, step: usize, state: &'a StepState) -> ();
    set_state(operation: &'a OperationId, state: OperationState) -> ();
    operation(id: &'a OperationId) -> Option<Operation>;
    open_operations() -> Vec<Operation>;
});

through!(Ledger {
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
});
