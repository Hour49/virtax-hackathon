//! Stands between the fleet and the fakes, on every port. It can hold every call back until the test
//! lets it go, lose the answer of one call, and it writes down everything that is never right,
//! whatever the test is about.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::oneshot;
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::ImageRef;
use yours_core::ids::{
    BuildHash, DiskId, FamilyId, MachineId, NetworkId, OperationId, PersonId, PointId, ReleaseId,
    UpdateId, VersionId,
};
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::ports::guest::{
    CommandResult, DialError, Dialer, Limits, Page, PageRequest, Workspace,
};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Networks, Phase, PlatformError, Points, Room, Seen, Size, Tag, Which,
};
use yours_core::sharing::{FactoryReport, Open, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::platform::{FakePlatform, PlatformCall, Strange};
use yours_testkit::run;

/// How one call loses its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loses {
    NotDone,
    Done,
    /// What it makes appears later. Only for calls that make something.
    Late,
    /// The program ends just before the call, or just after it happened: it never goes on.
    CrashBefore,
    CrashAfter,
}

/// One call to the outside.
#[derive(Debug, Clone)]
pub struct Call {
    pub name: &'static str,
    pub machine: Option<MachineId>,
    makes: Option<(PlatformCall, Tag)>,
    row: Option<MachineRecord>,
    /// It only asks, so it does not matter if a lost answer was done.
    pub asks: bool,
    /// Only one operation sees it, so it does not matter what others do before or after it. It is
    /// never held back: that would only make more orders, and no new meeting.
    is_private: bool,
}

impl Call {
    fn asks(name: &'static str) -> Self {
        Self {
            asks: true,
            ..Self::does(name)
        }
    }

    fn does(name: &'static str) -> Self {
        Self {
            name,
            machine: None,
            makes: None,
            row: None,
            asks: false,
            is_private: false,
        }
    }

    fn private(name: &'static str) -> Self {
        Self {
            is_private: true,
            ..Self::does(name)
        }
    }

    fn on(mut self, machine: &MachineId) -> Self {
        self.machine = Some(machine.clone());
        self
    }

    fn makes(name: &'static str, call: PlatformCall, tag: &Tag) -> Self {
        Self {
            makes: Some((call, tag.clone())),
            ..Self::does(name)
        }
    }

    pub fn is_making(&self) -> bool {
        self.makes.is_some()
    }

    fn row(record: &MachineRecord) -> Self {
        Self {
            row: Some(record.clone()),
            ..Self::does("save a machine")
        }
    }
}

#[derive(Default)]
struct State {
    holds: bool,
    waiting: Vec<(String, oneshot::Sender<()>)>,
    calls: Vec<Call>,
    loses: Option<(usize, Loses)>,
    /// The next questions to a machine that run into their time limit.
    silent: u32,
    /// How many health questions each machine left without an answer since its last one.
    unanswered: BTreeMap<MachineId, u32>,
    leases: BTreeMap<MachineId, u32>,
    limit_is_over: bool,
    wrong: Vec<String>,
}

pub struct Watch {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    state: Mutex<State>,
}

trait NoAnswer: Sized {
    fn no_answer() -> Self;
    fn is_full(&self) -> bool {
        false
    }
}

const WHY: &str = "a planned lost answer";

impl NoAnswer for PlatformError {
    fn no_answer() -> Self {
        Self::Unknown {
            why: WHY.to_owned(),
        }
    }
    fn is_full(&self) -> bool {
        matches!(self, Self::Full { .. })
    }
}

impl NoAnswer for DialError {
    fn no_answer() -> Self {
        Self::NoAnswer {
            why: WHY.to_owned(),
        }
    }
}

impl NoAnswer for LedgerError {
    fn no_answer() -> Self {
        Self::Failed {
            why: WHY.to_owned(),
        }
    }
}

impl Watch {
    pub fn new(platform: Arc<FakePlatform>, ledger: Arc<FakeLedger>) -> Self {
        Self {
            platform,
            ledger,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// From now on, every call waits until `let_go`. `false` lets all of them go.
    pub fn hold(&self, holds: bool) {
        let mut state = self.state();
        state.holds = holds;
        state.waiting.clear();
    }

    /// What waits now, in the order in which it came.
    pub fn waiting(&self) -> Vec<String> {
        let mut state = self.state();
        state.waiting.retain(|(_, go)| !go.is_closed());
        state.waiting.iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn let_go(&self, number: usize) {
        let (_, go) = self.state().waiting.remove(number);
        // Whoever waited may have been cancelled in the meantime.
        let _ = go.send(());
    }

    pub async fn turn(&self, name: String) {
        let wait = {
            let mut state = self.state();
            if !state.holds {
                return;
            }
            let (go, wait) = oneshot::channel();
            state.waiting.push((name, go));
            wait
        };
        // An error means that nothing is held back any more.
        let _ = wait.await;
    }

    pub fn calls(&self) -> Vec<Call> {
        self.state().calls.clone()
    }

    pub fn count(&self, name: &str) -> usize {
        self.calls().iter().filter(|call| call.name == name).count()
    }

    /// The answer of the call with this number gets lost, counted from now.
    pub fn lose(&self, number: usize, how: Loses) {
        let mut state = self.state();
        state.loses = Some((state.calls.len() + number, how));
    }

    /// A machine runs and does not answer: this many questions wait for their whole time limit.
    pub fn silence(&self, questions: u32) {
        self.state().silent = questions;
    }

    pub fn lease_begins(&self, machine: &MachineId) {
        *self.state().leases.entry(machine.clone()).or_default() += 1;
    }

    pub fn lease_ends(&self, machine: &MachineId) {
        if let Some(count) = self.state().leases.get_mut(machine) {
            *count -= 1;
        }
    }

    /// From now on a machine may be removed although somebody has a lease on it.
    pub fn lease_limit_is_over(&self) {
        self.state().limit_is_over = true;
    }

    pub fn wrong(&self, what: String) {
        self.state().wrong.push(what);
    }

    /// Everything that was never right so far.
    pub fn all_wrong(&self) -> Vec<String> {
        self.state().wrong.clone()
    }

    fn says(&self, machine: &MachineId) -> Option<MachineRecord> {
        run(self.ledger.machine(machine)).ok().flatten()
    }

    /// Looked at when the call really happens, not when it was asked for: that is when it does harm.
    fn check(&self, call: &Call) {
        match (&call.machine, call.name) {
            (Some(machine), "sleep") => self.check_sleep(machine),
            (Some(machine), "remove a machine") => self.check_removal(machine),
            _ => {}
        }
        if let Some((_, tag)) = &call.makes {
            self.check_tag(call.name, tag);
        }
        if let Some(row) = &call.row {
            self.check_row(row);
        }
    }

    fn check_sleep(&self, machine: &MachineId) {
        if self.has_lease(machine) {
            self.wrong(format!("{machine} was put to sleep with an open lease"));
        }
        let state = self.says(machine).map(|row| row.state);
        if state == Some(MachineState::Running) {
            self.wrong(format!("{machine} sleeps, and the ledger says it runs"));
        }
    }

    fn check_removal(&self, machine: &MachineId) {
        if self.has_lease(machine) && !self.state().limit_is_over {
            self.wrong(format!("{machine} was removed with an open lease"));
        }
        // The data service reads the ledger, so it refuses the machine from here on. A machine that
        // a point is made from has no row.
        let state = self.says(machine).map(|row| row.state);
        let may_go = matches!(
            state,
            None | Some(MachineState::Retiring | MachineState::Unknown | MachineState::Gone)
        );
        if !may_go {
            self.wrong(format!(
                "{machine} was removed while the ledger says {state:?}"
            ));
        }
    }

    fn has_lease(&self, machine: &MachineId) -> bool {
        let state = self.state();
        state.leases.get(machine).is_some_and(|open| *open > 0)
    }

    /// The operation is written down before it makes anything.
    fn check_tag(&self, name: &str, tag: &Tag) {
        let operation = run(self.ledger.operation(&tag.operation));
        let state = operation.ok().flatten().map(|operation| operation.state);
        if state != Some(OperationState::Open) {
            self.wrong(format!(
                "`{name}` for {tag:?}, and the ledger says {state:?}"
            ));
        }
    }

    fn check_row(&self, new: &MachineRecord) {
        let Some(old) = self.says(&new.id) else {
            return;
        };
        if old.state != new.state && !old.state.may_become(new.state) {
            self.wrong(format!(
                "{}: {:?} became {:?}",
                new.id, old.state, new.state
            ));
        }
        let same = (&old.world, &old.purpose, &old.operation);
        if same != (&new.world, &new.purpose, &new.operation) {
            self.wrong(format!("{} now serves somebody else", new.id));
        }
    }

    async fn step<'a, T: Send, E: NoAnswer + Send>(
        &'a self,
        call: Call,
        act: impl FnOnce() -> Answer<'a, T, E> + Send + 'a,
    ) -> Result<T, E> {
        let (name, asks) = (call.name, call.asks);
        let label = match &call.machine {
            Some(machine) => format!("{name} {machine}"),
            None => name.to_owned(),
        };
        let lost = {
            let mut state = self.state();
            let number = state.calls.len();
            state.calls.push(call.clone());
            state.loses.filter(|(lost, _)| *lost == number)
        };
        if !call.is_private {
            self.turn(label.clone()).await;
        }
        match lost {
            Some((_, Loses::NotDone)) => return Err(E::no_answer()),
            Some((_, Loses::Late)) => {
                if let Some((kind, _)) = &call.makes {
                    self.platform.strange.next(*kind, Strange::Late);
                }
            }
            Some((_, Loses::CrashBefore)) => std::future::pending().await,
            Some((_, Loses::Done | Loses::CrashAfter)) | None => {}
        }
        self.check(&call);
        let answer = act().await;
        // It has happened, and the fleet does not know yet.
        if !asks && !call.is_private {
            self.turn(format!("the answer of {label}")).await;
        }
        if let Err(error) = &answer
            && error.is_full()
        {
            self.wrong(format!("`{name}` was asked for without room"));
        }
        match lost {
            Some((_, Loses::CrashAfter)) => std::future::pending().await,
            Some((_, Loses::Done)) if answer.is_ok() => Err(E::no_answer()),
            _ => answer,
        }
    }

    /// The first call to a new fork can hang, and then only a new one helps. So the questions are short until two had no
    /// answer. Then the app is slow, and more questions would only give it more to do: each may take 10 seconds.
    fn may_take(&self, machine: &MachineId, time: Duration) {
        let unanswered = self.state().unanswered.get(machine).copied();
        let unanswered = unanswered.unwrap_or_default();
        let is_right = match unanswered {
            0 | 1 => time < Duration::from_secs(1),
            _ => time == Duration::from_secs(10),
        };
        if !is_right {
            self.wrong(format!(
                "after {unanswered} without an answer, a health question may take {time:?}"
            ));
        }
    }

    /// A question that nobody answers takes its whole time limit.
    async fn dial(
        &self,
        machine: &MachineId,
        request: &PageRequest,
        limits: Limits,
    ) -> Result<Page, DialError> {
        let is_health = request.path == "/health";
        if is_health {
            self.may_take(machine, limits.time);
        }
        let is_silent = {
            let mut state = self.state();
            let is_silent = state.silent > 0;
            state.silent = state.silent.saturating_sub(1);
            is_silent
        };
        let answer = if is_silent {
            Err(DialError::no_answer())
        } else {
            self.platform.send(machine, request, limits).await
        };
        match &answer {
            // Before the wait: whoever asks can end it at the same moment.
            Err(DialError::NoAnswer { .. }) => {
                if is_health {
                    let mut state = self.state();
                    *state.unanswered.entry(machine.clone()).or_default() += 1;
                }
                tokio::time::sleep(limits.time).await;
            }
            Err(DialError::NotReached { .. }) => {}
            Ok(_) | Err(DialError::TooLarge) => {
                self.state().unanswered.remove(machine);
            }
        }
        answer
    }
}

/// Every method of a port goes through `Watch::step` to the same method of the fake.
macro_rules! watched {
    ($port:ident on $fake:ident; $(
        $name:ident($($arg:ident: $kind:ty),*) -> $ok:ty, $error:ty = $call:expr;
    )*) => {
        impl $port for Watch {$(
            fn $name<'a>(&'a self, $($arg: $kind),*) -> Answer<'a, $ok, $error> {
                Box::pin(self.step($call, move || $port::$name(&*self.$fake, $($arg),*)))
            }
        )*}
    };
}

watched! { Machines on platform;
    create(image: &'a ImageRef, size: Size, network: &'a NetworkId, tag: &'a Tag)
        -> MachineId, PlatformError
        = Call::makes("create a machine", PlatformCall::CreateMachine, tag);
    start_from(point: &'a PointId, boot: &'a DiskId, network: &'a NetworkId, tag: &'a Tag)
        -> MachineId, PlatformError = Call::makes("fork", PlatformCall::Fork, tag);
    phase(machine: &'a MachineId) -> Phase, PlatformError = Call::asks("phase").on(machine);
    arrived(machine: &'a MachineId) -> (), PlatformError = Call::asks("arrived").on(machine);
    sleep(machine: &'a MachineId) -> (), PlatformError = Call::does("sleep").on(machine);
    wake(machine: &'a MachineId) -> (), PlatformError = Call::does("wake").on(machine);
    pause(machine: &'a MachineId) -> (), PlatformError = Call::does("pause").on(machine);
    resume(machine: &'a MachineId) -> (), PlatformError = Call::does("resume").on(machine);
    remove(machine: &'a MachineId) -> (), PlatformError
        = Call::does("remove a machine").on(machine);
    list(which: &'a Which) -> Vec<Seen<MachineId>>, PlatformError = Call::asks("list machines");
}

watched! { Points on platform;
    capture(machine: &'a MachineId, tag: &'a Tag) -> PointId, PlatformError
        = Call::makes("capture", PlatformCall::Capture, tag);
    ready(point: &'a PointId) -> (), PlatformError = Call::asks("point ready");
    copy_boot_disk(point: &'a PointId, tag: &'a Tag) -> DiskId, PlatformError
        = Call::makes("copy a disk", PlatformCall::CopyBootDisk, tag);
    remove(point: &'a PointId) -> (), PlatformError = Call::does("remove a point");
    list(which: &'a Which) -> Vec<Seen<PointId>>, PlatformError = Call::asks("list points");
}

watched! { Networks on platform;
    create(tag: &'a Tag) -> NetworkId, PlatformError
        = Call::makes("create a network", PlatformCall::CreateNetwork, tag);
    remove(network: &'a NetworkId) -> (), PlatformError = Call::does("remove a network");
    list(which: &'a Which) -> Vec<Seen<NetworkId>>, PlatformError = Call::asks("list networks");
}

watched! { Disks on platform;
    create(bytes: u64, tag: &'a Tag) -> DiskId, PlatformError
        = Call::makes("create a disk", PlatformCall::CreateDisk, tag);
    remove(disk: &'a DiskId) -> (), PlatformError = Call::does("remove a disk");
    list(which: &'a Which) -> Vec<Seen<DiskId>>, PlatformError = Call::asks("list disks");
}

watched! { Capacity on platform;
    room() -> Room, PlatformError = Call::asks("room");
}

watched! { Workspace on platform;
    read_all(machine: &'a MachineId) -> Vec<SourceFile>, PlatformError
        = Call::asks("read files").on(machine);
    write(machine: &'a MachineId, files: &'a [SourceFile]) -> (), PlatformError
        = Call::does("write files").on(machine);
    remove(machine: &'a MachineId, file: &'a FilePath) -> (), PlatformError
        = Call::does("remove a file").on(machine);
    run(machine: &'a MachineId, command: &'a [String], limits: Limits)
        -> CommandResult, PlatformError = Call::does("run a command").on(machine);
}

impl Dialer for Watch {
    fn send<'a>(
        &'a self,
        machine: &'a MachineId,
        request: &'a PageRequest,
        limits: Limits,
    ) -> Answer<'a, Page, DialError> {
        let call = Call::asks("ask the app").on(machine);
        Box::pin(self.step(call, move || Box::pin(self.dial(machine, request, limits))))
    }
}

watched! { Ledger on ledger;
    save_machine(machine: &'a MachineRecord) -> (), LedgerError = Call::row(machine);
    machine(id: &'a MachineId) -> Option<MachineRecord>, LedgerError = Call::asks("read a machine");
    machines() -> Vec<MachineRecord>, LedgerError = Call::asks("read all machines");
    save_base(base: &'a Base) -> (), LedgerError = Call::does("save a base");
    base(release: &'a ReleaseId) -> Option<Base>, LedgerError = Call::asks("read a base");
    bases() -> Vec<Base>, LedgerError = Call::asks("read all bases");
    remove_base(release: &'a ReleaseId) -> (), LedgerError = Call::does("remove a base");
    save_version(version: &'a VersionRecord) -> (), LedgerError = Call::does("save a version");
    replace_version(was: Option<&'a VersionRecord>, now: &'a VersionRecord) -> (), LedgerError = Call::does("save a version");
    version(id: &'a VersionId) -> Option<VersionRecord>, LedgerError = Call::asks("read a version");
    versions() -> Vec<VersionRecord>, LedgerError = Call::asks("read all versions");
    approve(approval: &'a Approval) -> (), LedgerError = Call::does("approve");
    take_back(build: &'a BuildHash, at: Time) -> (), LedgerError = Call::does("take back");
    approval(build: &'a BuildHash) -> Option<Approval>, LedgerError = Call::asks("read an approval");
    set_sharing(version: &'a VersionId, from: Sharing, to: Sharing) -> (), LedgerError = Call::does("set sharing");
    add_shared_wish(wish: &'a SharedWish) -> (), LedgerError = Call::does("add a shared wish");
    shared_wish(family: &'a FamilyId) -> Option<SharedWish>, LedgerError = Call::asks("read shared wish");
    shared_wishes() -> Vec<SharedWish>, LedgerError = Call::asks("read shared wishes");
    set_factory_report(family: &'a FamilyId, report: &'a FactoryReport) -> (), LedgerError = Call::does("set a report");
    add_joined(family: &'a FamilyId, person: &'a PersonId) -> (), LedgerError = Call::does("add who joined");
    change_open(family: &'a FamilyId, was: Option<&'a Open>, now: &'a Open) -> (), LedgerError = Call::does("change who may use it");
    save_update(update: &'a UpdateRecord) -> (), LedgerError = Call::does("save an update");
    replace_update(was: Option<&'a UpdateRecord>, now: &'a UpdateRecord) -> (), LedgerError = Call::does("save an update");
    update(id: &'a UpdateId) -> Option<UpdateRecord>, LedgerError = Call::asks("read an update");
    updates() -> Vec<UpdateRecord>, LedgerError = Call::asks("read all updates");
}

watched! { OperationLog on ledger;
    add_operation(operation: &'a Operation) -> (), LedgerError = Call::private("add an operation");
    set_step(operation: &'a OperationId, step: usize, state: &'a StepState) -> (), LedgerError
        = Call::private("set a step");
    set_state(operation: &'a OperationId, state: OperationState) -> (), LedgerError
        = Call::private("set an operation");
    operation(id: &'a OperationId) -> Option<Operation>, LedgerError
        = Call::asks("read an operation");
    open_operations() -> Vec<Operation>, LedgerError = Call::asks("read open operations");
}
