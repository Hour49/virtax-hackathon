//! Data requests that are under way while something else changes. The test holds a call to the store
//! or the ledger, so it chooses the order. Nothing here waits for a time.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod support;

use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};
use support::*;
use yours_access::{Access, Error, MOST_RUNNING, Operation, Output, PageEnd, SaveUncertain};
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Refusal, Role};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::ids::*;
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::{self, OperationState, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::live::*;
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::sharing::{FactoryReport, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};
use yours_testkit::build::*;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::run;

/// A store or a ledger whose slow calls stand still as long as the test wants.
struct Held<T> {
    inner: Arc<T>,
    holds: AtomicBool,
    /// Only for the ledger: does the lookup of a machine wait too?
    holds_machines: AtomicBool,
    /// How often it was asked, for the calls that can wait.
    calls: AtomicUsize,
}

impl<T> Held<T> {
    fn new(inner: &Arc<T>, holds: bool) -> Arc<Self> {
        Arc::new(Self {
            inner: inner.clone(),
            holds: AtomicBool::new(holds),
            holds_machines: AtomicBool::new(true),
            calls: AtomicUsize::new(0),
        })
    }

    fn let_go(&self) {
        self.holds.store(false, Ordering::SeqCst);
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    async fn wait(&self) {
        self.calls.fetch_add(1, Ordering::SeqCst);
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

struct Stage {
    rig: Rig,
    store: Arc<Held<FakeLive>>,
    ledger: Arc<Held<FakeLedger>>,
    access: Access,
}

fn stage(rig: Rig, holds_store: bool, holds_ledger: bool) -> Stage {
    let store = Held::new(&rig.live, holds_store);
    let ledger = Held::new(&rig.ledger, holds_ledger);
    let access = Access::new(
        key(),
        rig.clock.clone(),
        ledger.clone(),
        store.clone(),
        rig.pages.clone(),
    );
    Stage {
        rig,
        store,
        ledger,
        access,
    }
}

/// `pupil-1` sends a message.
fn saving() -> Rig {
    let mut rig = Rig::current();
    rig.op = message("teacher-1");
    rig
}

impl Stage {
    fn send(&self) -> Answer<'_, Output, Error> {
        let wire = self.rig.wire.as_ref();
        self.access.execute(&self.rig.caller, wire, &self.rig.op)
    }

    /// A request that has come as far as it can.
    fn started(&self) -> Answer<'_, Output, Error> {
        waits(self.send())
    }

    /// The answer to a request that must not wait for anything. `run` would wait forever.
    fn at_once(&self) -> Result<Output, Error> {
        let mut context = Context::from_waker(Waker::noop());
        match self.send().as_mut().poll(&mut context) {
            Poll::Ready(result) => result,
            Poll::Pending => panic!("it was let through and waits for the store"),
        }
    }

    fn end(&self) -> Result<(), SaveUncertain> {
        self.access.end(&self.rig.pass.request, PageEnd::Finished)
    }

    fn messages(&self) -> usize {
        let from = Visitor::new("teacher-1").arrive();
        let read = Read::Messages { about_pupil: None };
        let seen = run(self.rig.live.read(&from, &read, self.rig.clock.now())).unwrap();
        seen["items"].as_array().unwrap().len()
    }
}

/// Lets a request come as far as it can, and it must not come to its end.
fn waits<'a>(mut request: Answer<'a, Output, Error>) -> Answer<'a, Output, Error> {
    let mut context = Context::from_waker(Waker::noop());
    let first = request.as_mut().poll(&mut context);
    assert!(first.is_pending(), "{first:?}");
    request
}

#[test]
fn a_page_that_ends_first_starts_nothing() {
    let stage = stage(saving(), false, true);
    let before = stage.messages();
    let save = stage.started();
    assert_eq!(stage.end(), Ok(()));
    stage.ledger.let_go();
    assert_eq!(run(save), Err(Error::Refused(Refusal::PageEnded)));
    assert_eq!(stage.messages(), before);
}

#[test]
fn a_save_that_started_first_is_uncertain_at_the_end_and_goes_on() {
    let stage = stage(saving(), true, false);
    let before = stage.messages();
    let save = stage.started();
    assert_eq!(stage.end(), Err(SaveUncertain));
    // Nothing new starts, also while the old one still runs.
    assert_eq!(stage.at_once(), Err(Error::Refused(Refusal::PageEnded)));
    stage.store.let_go();
    assert!(matches!(run(save), Ok(Output::Saved(Saved::Now(_)))));
    assert_eq!(stage.messages(), before + 1);
}

#[test]
fn the_end_of_a_page_tells_of_a_save_without_a_certain_answer() {
    let quiet = stage(saving(), false, false);
    assert!(quiet.at_once().is_ok());
    quiet.rig.live.faults.next(LiveCall::Save, LiveFault::Fails);
    assert_eq!(quiet.at_once(), Err(Error::StoreUnavailable));
    assert_eq!(quiet.end(), Ok(()));

    let mut lost = stage(saving(), false, false);
    lost.rig
        .live
        .faults
        .next(LiveCall::Save, LiveFault::LostButDone);
    assert_eq!(lost.at_once(), Err(Error::SaveUncertain));
    // A good answer to another save does not make this one certain.
    if let yours_access::Operation::Save { step, .. } = &mut lost.rig.op {
        *step = yours_testkit::build::step(2);
    }
    assert!(matches!(lost.at_once(), Ok(Output::Saved(Saved::Now(_)))));
    // Also when another page opens after this pass has run out.
    lost.rig.clock.pass(60);
    let mut next = lost.rig.pages.first().unwrap().clone();
    next.pass = Visitor::new("pupil-1").at(lost.rig.clock.now()).pass();
    next.pass.request = RequestId::new("request-next").unwrap();
    lost.access.open(next).unwrap();
    assert_eq!(lost.end(), Err(SaveUncertain));

    let dropped = stage(saving(), true, false);
    drop(dropped.started());
    assert_eq!(dropped.end(), Err(SaveUncertain));

    let read = stage(Rig::current(), true, false);
    let _running = read.started();
    assert_eq!(read.end(), Ok(()));
}

#[test]
fn a_page_has_four_places_and_gets_them_back() {
    let stage = stage(Rig::current(), true, false);
    assert_eq!(MOST_RUNNING, 4);
    let mut running: Vec<_> = (0..MOST_RUNNING).map(|_| stage.started()).collect();
    assert_eq!(stage.at_once(), Err(Error::TooManyRequests));
    // Cancelled: the caller went away.
    running.pop();
    running.push(stage.started());
    assert_eq!(stage.at_once(), Err(Error::TooManyRequests));
    // Ended, one after a good answer and one after a failure.
    stage.store.let_go();
    assert!(run(running.pop().unwrap()).is_ok());
    let faults = &stage.rig.live.faults;
    faults.next(LiveCall::Read, LiveFault::Fails);
    let failed = run(running.pop().unwrap());
    assert_eq!(failed, Err(Error::StoreUnavailable));
    stage.store.holds.store(true, Ordering::SeqCst);
    let _more = [stage.started(), stage.started()];
    assert_eq!(stage.at_once(), Err(Error::TooManyRequests));
}

#[test]
fn the_places_of_one_page_are_not_those_of_another() {
    let mut rig = Rig::current();
    let mut other = rig.pages.first().unwrap().clone();
    other.pass.request = RequestId::new("request-second").unwrap();
    let wire = signed(&claims(&other.pass));
    rig.pages.push(other);
    let mut stage = stage(rig, true, false);
    stage.access = stage.access.with_most_running(1);
    let _running = stage.started();
    assert_eq!(stage.at_once(), Err(Error::TooManyRequests));
    let (caller, op) = (&stage.rig.caller, &stage.rig.op);
    let mut second = stage.access.execute(caller, Some(&wire), op);
    let mut context = Context::from_waker(Waker::noop());
    assert!(second.as_mut().poll(&mut context).is_pending());
}

#[test]
fn a_machine_that_retires_during_the_lookup_is_refused() {
    let mut stage = stage(saving(), false, true);
    let before = stage.messages();
    let mut machine = stage.rig.machine.clone();
    machine.state = MachineState::Retiring;
    stage.rig.machine = machine.clone();
    // Only the version waits. A machine that is read before it would still be running.
    stage.ledger.holds_machines.store(false, Ordering::SeqCst);
    let save = stage.started();
    run(stage.rig.ledger.save_machine(&machine)).unwrap();
    stage.ledger.let_go();
    assert_eq!(run(save), Err(Error::Refused(Refusal::MachineNotRunning)));
    assert_eq!(stage.messages(), before);
}

/// `/v1/me` tells the app the time.
fn told(rig: &Rig) -> Value {
    let Ok(Output::Read(me)) = rig.result() else {
        return Value::Null;
    };
    me["now"].clone()
}

#[test]
fn a_test_world_gets_its_fixed_time_and_the_live_world_never() {
    let mut rig = Rig::main();
    let fixed = at(rig.clock.now().seconds() - 86_400);
    rig.pages[0].fixed_time = Some(fixed);
    let real = told(&rig);
    assert_eq!(real, json!("2026-12-23T12:00:00Z"));

    let world = World::Test(TestWorldId::new("copy").unwrap());
    let school = yours_testkit::school::School::invented();
    rig.live
        .add_world(world.clone(), school, release("release-1"));
    let change = AccessChange::MoveTo(rig.pass.app_version.clone());
    run(rig
        .live
        .change_access(&world, &rig.pass.person, &change, fixed))
    .unwrap();
    rig.machine.world = world;
    rig.sync();
    rig.pages[0].fixed_time = Some(fixed);
    assert_eq!(told(&rig), json!("2026-12-22T12:00:00Z"));
    // The pass still runs out in real time.
    rig.clock.pass(60);
    rig.deny(Refusal::PassExpired);
}

#[test]
fn a_save_must_name_the_form_of_its_page() {
    let mut stage = stage(saving(), false, false);
    let before = stage.messages();
    let good = stage.rig.op.clone();
    if let yours_access::Operation::Save { form, .. } = &mut stage.rig.op {
        *form = FormId::new("c".repeat(32)).unwrap();
    }
    assert_eq!(stage.at_once(), Err(Error::OtherForm));
    // A page that came without a form can save nothing, whatever the app says.
    stage.rig.pages[0].form = None;
    assert_eq!(stage.rig.result(), Err(Error::OtherForm));
    assert_eq!(stage.messages(), before);
    // It was refused before it started, so nothing is uncertain.
    stage.rig.op = good;
    assert!(stage.at_once().is_ok());
    assert_eq!(stage.end(), Ok(()));
}

/// `pupil-1` sends the same message in contract 2, on the data of release 2.
fn saving_v2() -> Rig {
    let mut rig = Rig::current();
    let state: &dyn ReleaseState = rig.live.as_ref();
    run(state.migrate(&World::Live, &[contract_2()])).unwrap();
    let write = class_app_v2::NewMessage {
        to: person("teacher-1"),
        about_pupil: person("pupil-1"),
        text: yours_core::text::Text::new("test message").unwrap(),
        teacher_only: false,
    };
    rig.op = Operation::SaveV2 {
        step: step(1),
        form: form(),
        write: class_app_v2::Write::CreateMessage(write),
    };
    rig
}

fn refused(why: Refusal) -> Result<Output, Error> {
    Err(Error::Refused(why))
}

#[test]
fn contract_2_reads_and_saves_as_the_store_says() {
    let mut rig = saving_v2();
    let Ok(Output::Saved(Saved::Now(sent))) = rig.result() else {
        panic!("not saved: {:?}", rig.result())
    };
    assert_eq!(sent["teacher_only"], json!(false));
    assert_eq!(rig.result(), Ok(Output::Saved(Saved::Before(sent.clone()))));
    rig.op = Operation::ReadV2(Read::Messages { about_pupil: None });
    let Ok(Output::Read(list)) = rig.result() else {
        panic!("not read: {:?}", rig.result())
    };
    assert_eq!(list["items"].as_array().unwrap().last(), Some(&sent));
}

/// Everything that a page and its pass are checked for, for a save in contract 2.
#[test]
fn a_page_has_the_same_rules_in_contract_2() {
    let mut stage = stage(saving_v2(), false, false);
    let before = stage.messages();
    let good = stage.rig.op.clone();
    if let Operation::SaveV2 { form, .. } = &mut stage.rig.op {
        *form = FormId::new("c".repeat(32)).unwrap();
    }
    assert_eq!(stage.at_once(), Err(Error::OtherForm));
    stage.rig.op = good;

    let mut rig = saving_v2();
    rig.pages[0].form = None;
    assert_eq!(rig.result(), Err(Error::OtherForm));
    rig.pages[0].form = Some(form());
    rig.pages[0].may_write = false;
    rig.deny(Refusal::OperationNotAllowed);
    rig.wire = None;
    rig.deny(Refusal::PassInvalid);
    rig.op = Operation::ReadV2(Read::Me);
    rig.deny(Refusal::PassInvalid);

    assert_eq!(stage.messages(), before);
    assert!(stage.at_once().is_ok());
    assert_eq!(stage.end(), Ok(()));
    assert_eq!(stage.at_once(), refused(Refusal::PageEnded));
    stage.rig.op = Operation::ReadV2(Read::Me);
    assert_eq!(stage.at_once(), refused(Refusal::PageEnded));
}

#[test]
fn a_save_in_contract_2_can_be_uncertain_and_a_read_never() {
    let mut running = stage(saving_v2(), true, false);
    let save = running.started();
    assert_eq!(running.end(), Err(SaveUncertain));
    drop(save);

    let lost = stage(saving_v2(), false, false);
    let faults = &lost.rig.live.faults;
    faults.next(LiveCall::Save, LiveFault::LostButDone);
    assert_eq!(lost.at_once(), Err(Error::SaveUncertain));
    assert_eq!(lost.end(), Err(SaveUncertain));

    running = stage(saving_v2(), false, false);
    running.rig.op = Operation::ReadV2(Read::Me);
    let faults = &running.rig.live.faults;
    faults.next(LiveCall::Read, LiveFault::Lost);
    assert_eq!(running.at_once(), Err(Error::StoreUnavailable));
    assert_eq!(running.end(), Ok(()));
}

#[test]
fn both_contracts_share_the_four_places_of_a_page() {
    let mut stage = stage(saving_v2(), true, false);
    let new = Operation::ReadV2(Read::Me);
    let old = Operation::Read(Read::Me);
    let save = std::mem::replace(&mut stage.rig.op, Operation::Read(Read::Me));
    let (caller, wire) = (&stage.rig.caller, stage.rig.wire.as_ref());
    let send = |op| stage.access.execute(caller, wire, op);
    let _running = [&old, &new, &save, &new].map(|op| waits(send(op)));
    for op in [&old, &new, &save] {
        let mut context = Context::from_waker(Waker::noop());
        let fifth = send(op).as_mut().poll(&mut context);
        assert_eq!(fifth, Poll::Ready(Err(Error::TooManyRequests)), "{op:?}");
    }
}

/// The ledger is shared by everyone too, so waiting for it takes a place.
#[test]
fn requests_that_wait_for_the_ledger_have_a_place_already() {
    let stage = stage(saving(), false, true);
    let before = stage.messages();
    let mut waiting: Vec<_> = (0..MOST_RUNNING).map(|_| stage.started()).collect();
    let calls = stage.ledger.calls();
    assert_eq!(stage.at_once(), Err(Error::TooManyRequests));
    assert_eq!(stage.ledger.calls(), calls);

    // One is dropped while it waits: its place is free, for one.
    waiting.pop();
    waiting.push(stage.started());
    assert_eq!(stage.at_once(), Err(Error::TooManyRequests));

    // None of them has reached the store, so nothing is uncertain and nothing is saved.
    assert_eq!(stage.end(), Ok(()));
    stage.ledger.let_go();
    for request in waiting {
        assert_eq!(run(request), Err(Error::Refused(Refusal::PageEnded)));
    }
    assert_eq!(stage.messages(), before);
}

#[test]
fn a_request_that_is_dropped_or_refused_before_the_store_is_not_uncertain() {
    let mut stage = stage(saving(), false, true);
    drop(stage.started());
    let refused = stage.started();
    let mut machine = stage.rig.machine.clone();
    machine.state = MachineState::Retiring;
    run(stage.rig.ledger.save_machine(&machine)).unwrap();
    stage.ledger.let_go();
    assert_eq!(
        run(refused),
        Err(Error::Refused(Refusal::MachineNotRunning))
    );
    // Both places are free again.
    stage.access = stage.access.with_most_running(1);
    machine.state = MachineState::Running;
    run(stage.rig.ledger.save_machine(&machine)).unwrap();
    assert!(stage.at_once().is_ok());
    assert_eq!(stage.end(), Ok(()));
}

/// Without an open page of its own, a call is always refused. The ledger only says which line of the
/// decision it was, so a flood of them gets four places in all.
#[test]
fn calls_without_an_open_page_share_four_places_and_take_none_from_a_page() {
    let stage = stage(Rig::current(), false, true);
    let other = machine("machine-2");
    let ended = {
        let mut pass = stage.rig.pass.clone();
        pass.request = RequestId::new("request-ended").unwrap();
        signed(&claims(&pass))
    };
    // Signed by us, but not what the router wrote down for this page.
    let altered = {
        let mut pass = stage.rig.pass.clone();
        pass.action = action("another action");
        signed(&claims(&pass))
    };
    let (caller, op) = (&stage.rig.caller, &stage.rig.op);
    // The last one has the right pass, but comes from another machine.
    let calls = [
        (caller, None),
        (caller, Some(&altered)),
        (caller, Some(&ended)),
        (&other, stage.rig.wire.as_ref()),
    ];
    let send = |(caller, wire)| stage.access.execute(caller, wire, op);
    let mut waiting: Vec<_> = calls.into_iter().map(|call| waits(send(call))).collect();
    let asked = stage.ledger.calls();
    assert_eq!(asked, calls.len());
    for call in calls {
        let mut context = Context::from_waker(Waker::noop());
        let fifth = send(call).as_mut().poll(&mut context);
        assert_eq!(fifth, Poll::Ready(Err(Error::TooManyRequests)));
    }
    assert_eq!(stage.ledger.calls(), asked);

    let mut honest: Vec<_> = (0..MOST_RUNNING).map(|_| stage.started()).collect();
    stage.ledger.let_go();
    let answers: Vec<_> = waiting.drain(..).map(run).collect();
    // One lookup for each stranger, whatever its pass says: no version is looked up for it.
    assert_eq!(stage.ledger.calls(), asked + honest.len());
    assert_eq!(run(honest.remove(0)), Rig::missing_record());
    let expected = [
        Refusal::PassInvalid,
        Refusal::PassInvalid,
        Refusal::PageEnded,
        Refusal::MachineUnknown,
    ];
    assert_eq!(answers, expected.map(|why| Err(Error::Refused(why))));
    // And their places are free again.
    assert_eq!(run(send((caller, None))), Err(invalid()));
}
