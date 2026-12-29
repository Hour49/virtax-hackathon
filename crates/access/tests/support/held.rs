//! A store and a ledger whose calls stand still as long as a test wants.
#![allow(dead_code)]

use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::Poll;
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Role};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::ids::*;
use yours_core::machine::MachineRecord;
use yours_core::operation::{self, OperationState, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::live::*;
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::sharing::{FactoryReport, Open, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;

/// A store or a ledger whose slow calls stand still as long as the test wants.
pub struct Held<T> {
    inner: Arc<T>,
    pub holds: AtomicBool,
    /// Only for the ledger: does the lookup of a machine wait too?
    pub holds_machines: AtomicBool,
    /// Only for the store: what it writes into the span of a request while it waits (spec 02).
    pub waits_for: Option<&'static str>,
    /// How often it was asked, for the calls that can wait.
    calls: AtomicUsize,
}

impl<T> Held<T> {
    pub fn new(inner: &Arc<T>, holds: bool) -> Arc<Self> {
        Arc::new(Self {
            inner: inner.clone(),
            holds: AtomicBool::new(holds),
            holds_machines: AtomicBool::new(true),
            waits_for: None,
            calls: AtomicUsize::new(0),
        })
    }

    pub fn that_says(inner: &Arc<T>, waits_for: &'static str) -> Arc<Self> {
        Arc::new(Self {
            inner: inner.clone(),
            holds: AtomicBool::new(true),
            holds_machines: AtomicBool::new(true),
            waits_for: Some(waits_for),
            calls: AtomicUsize::new(0),
        })
    }

    pub fn let_go(&self) {
        self.holds.store(false, Ordering::SeqCst);
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    async fn wait(&self) {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(what) = self.waits_for {
            tracing::Span::current().record("waits_for", what);
        }
        std::future::poll_fn(|_| match self.holds.load(Ordering::SeqCst) {
            true => Poll::Pending,
            false => Poll::Ready(()),
        })
        .await;
    }
}

/// Methods that go straight to the fake.
macro_rules! pass_on {
    ($(fn $name:ident($($arg:ident: $kind:ty),*) -> $answer:ty;)*) => {$(
        fn $name<'a>(&'a self, $($arg: $kind),*) -> $answer { self.inner.$name($($arg),*) }
    )*};
}

impl LiveStore for Held<FakeLive> {
    fn read<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a Read,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        Box::pin(async move {
            self.wait().await;
            self.inner.read(from, read, now).await
        })
    }
    fn save<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        Box::pin(async move {
            self.wait().await;
            self.inner.save(from, step, write, now).await
        })
    }
    fn read_v2<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a Read,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        Box::pin(async move {
            self.wait().await;
            self.inner.read_v2(from, read, now).await
        })
    }
    fn save_v2<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a class_app_v2::Write,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        Box::pin(async move {
            self.wait().await;
            self.inner.save_v2(from, step, write, now).await
        })
    }
    pass_on! {
        fn record(world: &'a World, person: &'a PersonId, record: &'a ExtraRef) -> Answer<'a, Option<Value>, StoreError>;
        fn records(world: &'a World, person: &'a PersonId, family: &'a FamilyId) -> Answer<'a, Vec<ExtraKey>, StoreError>;
        fn role(world: &'a World, person: &'a PersonId) -> Answer<'a, Option<Role>, StoreError>;
        fn access(world: &'a World, person: &'a PersonId) -> Answer<'a, Option<PersonAccess>, StoreError>;
        fn everyone(world: &'a World) -> Answer<'a, Vec<(PersonId, PersonAccess)>, StoreError>;
        fn change_access(world: &'a World, person: &'a PersonId, change: &'a AccessChange, now: Time) -> Answer<'a, PersonAccess, ChangeError>;
        fn add_session(session: &'a Session) -> Answer<'a, (), StoreError>;
        fn session(key: &'a Secret<String>, now: Time) -> Answer<'a, Option<Session>, StoreError>;
        fn end_session(key: &'a Secret<String>) -> Answer<'a, (), StoreError>;
        fn add_job(job: &'a Job) -> Answer<'a, (), StoreError>;
        fn finish_job(job: &'a JobId) -> Answer<'a, (), StoreError>;
    }
    fn waiting_jobs(&self) -> Answer<'_, Vec<Job>, StoreError> {
        self.inner.waiting_jobs()
    }
}

impl Ledger for Held<FakeLedger> {
    fn machine<'a>(&'a self, id: &'a MachineId) -> Answer<'a, Option<MachineRecord>, LedgerError> {
        Box::pin(async move {
            if self.holds_machines.load(Ordering::SeqCst) {
                self.wait().await;
            }
            self.inner.machine(id).await
        })
    }
    fn version<'a>(&'a self, id: &'a VersionId) -> Answer<'a, Option<VersionRecord>, LedgerError> {
        Box::pin(async move {
            self.wait().await;
            self.inner.version(id).await
        })
    }
    pass_on! {
        fn save_machine(machine: &'a MachineRecord) -> Answer<'a, (), LedgerError>;
        fn save_base(base: &'a Base) -> Answer<'a, (), LedgerError>;
        fn base(release: &'a ReleaseId) -> Answer<'a, Option<Base>, LedgerError>;
        fn remove_base(release: &'a ReleaseId) -> Answer<'a, (), LedgerError>;
        fn save_version(version: &'a VersionRecord) -> Answer<'a, (), LedgerError>;
        fn replace_version(was: Option<&'a VersionRecord>, now: &'a VersionRecord) -> Answer<'a, (), LedgerError>;
        fn approve(approval: &'a Approval) -> Answer<'a, (), LedgerError>;
        fn take_back(build: &'a BuildHash, at: Time) -> Answer<'a, (), LedgerError>;
        fn approval(build: &'a BuildHash) -> Answer<'a, Option<Approval>, LedgerError>;
        fn set_sharing(version: &'a VersionId, from: Sharing, to: Sharing) -> Answer<'a, (), LedgerError>;
        fn add_shared_wish(wish: &'a SharedWish) -> Answer<'a, (), LedgerError>;
        fn shared_wish(family: &'a FamilyId) -> Answer<'a, Option<SharedWish>, LedgerError>;
        fn set_factory_report(family: &'a FamilyId, report: &'a FactoryReport) -> Answer<'a, (), LedgerError>;
        fn add_joined(family: &'a FamilyId, person: &'a PersonId) -> Answer<'a, (), LedgerError>;
        fn change_open(family: &'a FamilyId, was: Option<&'a Open>, now: &'a Open) -> Answer<'a, (), LedgerError>;
        fn save_update(update: &'a UpdateRecord) -> Answer<'a, (), LedgerError>;
        fn replace_update(was: Option<&'a UpdateRecord>, now: &'a UpdateRecord) -> Answer<'a, (), LedgerError>;
        fn update(id: &'a UpdateId) -> Answer<'a, Option<UpdateRecord>, LedgerError>;
    }
    fn machines(&self) -> Answer<'_, Vec<MachineRecord>, LedgerError> {
        self.inner.machines()
    }
    fn bases(&self) -> Answer<'_, Vec<Base>, LedgerError> {
        self.inner.bases()
    }
    fn versions(&self) -> Answer<'_, Vec<VersionRecord>, LedgerError> {
        self.inner.versions()
    }
    fn shared_wishes(&self) -> Answer<'_, Vec<SharedWish>, LedgerError> {
        self.inner.shared_wishes()
    }
    fn updates(&self) -> Answer<'_, Vec<UpdateRecord>, LedgerError> {
        self.inner.updates()
    }
}

impl OperationLog for Held<FakeLedger> {
    pass_on! {
        fn add_operation(operation: &'a operation::Operation) -> Answer<'a, (), LedgerError>;
        fn set_step(operation: &'a OperationId, step: usize, state: &'a StepState) -> Answer<'a, (), LedgerError>;
        fn set_state(operation: &'a OperationId, state: OperationState) -> Answer<'a, (), LedgerError>;
        fn operation(id: &'a OperationId) -> Answer<'a, Option<operation::Operation>, LedgerError>;
    }
    fn open_operations(&self) -> Answer<'_, Vec<operation::Operation>, LedgerError> {
        self.inner.open_operations()
    }
}
