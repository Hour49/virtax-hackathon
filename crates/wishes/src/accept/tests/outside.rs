//! Every call of the program to its ports goes through here. A test can hold the calls back, let
//! something happen just before one of them, or decide what goes wrong with it.

use serde_json::Value;
use std::collections::BTreeMap;
use std::future::pending;
use std::sync::{Arc, Mutex, MutexGuard};
use yours_core::Answer;
use yours_core::access::{Arrived, PersonAccess, Role};
use yours_core::formats::change::{FilePath, SourceFile};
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
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::ports::guest::{CommandResult, Limits, Workspace};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::ports::live::{
    AccessChange, ChangeError, DataError, Gate, Job, LiveRelease, LiveStore, ReleaseState, Saved,
    Session, StoreError, Switch, SwitchError,
};
use yours_core::ports::platform::PlatformError;
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_core::sharing::{FactoryReport, Open, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord, WishState};
use yours_testkit::orders::Turns;

/// What goes wrong with one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// The program ends just before the call, or just after it.
    CrashBefore,
    CrashAfter,
    /// No answer, and it did not happen.
    Lost,
    /// No answer, and it happened.
    LostButDone,
}

pub const TROUBLE: [Trouble; 4] = [
    Trouble::CrashBefore,
    Trouble::CrashAfter,
    Trouble::Lost,
    Trouble::LostButDone,
];

/// The calls that see or change what others work on at the same time. Only these are held back: with
/// the others there would be more orders, and no new meeting.
const SHARED: [&str; 9] = [
    "access",
    "change_access",
    "open_operations",
    "operation",
    "publish",
    "retire",
    "replace_version",
    "version",
    "versions",
];

type Act = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct State {
    calls: Vec<&'static str>,
    trouble: BTreeMap<usize, Trouble>,
    acts: BTreeMap<usize, Act>,
    saved: Vec<(VersionId, WishState)>,
    lie: Option<SourceFile>,
}

#[derive(Default)]
pub struct Outside {
    pub turns: Turns,
    state: Mutex<State>,
}

impl Outside {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// The names of the calls so far. The number of a call is its place here, from 0.
    pub fn calls(&self) -> Vec<&'static str> {
        self.state().calls.clone()
    }

    /// Every state that the ledger was given for a wish, in order.
    pub fn saved(&self) -> Vec<(VersionId, WishState)> {
        self.state().saved.clone()
    }

    /// Counts from here on. Whatever was planned and did not happen is off.
    pub fn forget(&self) {
        let lie = self.state().lie.take();
        *self.state() = State {
            lie,
            ..State::default()
        };
    }

    pub fn trouble(&self, number: usize, what: Trouble) {
        self.state().trouble.insert(number, what);
    }

    /// Something happens just before this call.
    pub fn before(&self, number: usize, act: impl FnOnce() + Send + 'static) {
        self.state().acts.insert(number, Box::new(act));
    }

    /// From now on, whoever reads the files of a machine gets this one in place of the real one.
    pub fn lie_about(&self, file: SourceFile) {
        self.state().lie = Some(file);
    }

    async fn call<T: Send, E: Send>(
        &self,
        name: &'static str,
        no_answer: E,
        work: Answer<'_, T, E>,
    ) -> Result<T, E> {
        if SHARED.contains(&name) {
            self.turns.turn(name).await;
        }
        let (act, trouble) = {
            let mut state = self.state();
            let number = state.calls.len();
            state.calls.push(name);
            (state.acts.remove(&number), state.trouble.remove(&number))
        };
        if let Some(act) = act {
            act();
        }
        match trouble {
            None => work.await,
            Some(Trouble::CrashBefore) => pending().await,
            Some(Trouble::CrashAfter) => {
                drop(work.await);
                pending().await
            }
            Some(Trouble::Lost) => Err(no_answer),
            Some(Trouble::LostButDone) => {
                work.await?;
                Err(no_answer)
            }
        }
    }
}

const WHY: &str = "a planned lost answer";

fn store() -> StoreError {
    let why = WHY.to_owned();
    StoreError::Unknown { why }
}

fn ledger() -> LedgerError {
    let why = WHY.to_owned();
    LedgerError::Failed { why }
}

fn platform() -> PlatformError {
    let why = WHY.to_owned();
    PlatformError::Unknown { why }
}

/// One of the fakes, with `Outside` in front of it.
pub struct Through<T>(pub Arc<T>, pub Arc<Outside>);

/// The methods of a port, each with its arguments, its answer and its error.
macro_rules! through {
    ($no_answer:ident; $($name:ident($($arg:ident: $type:ty),*) -> $ok:ty, $error:ty;)*) => {$(
        fn $name<'a>(&'a self $(, $arg: $type)*) -> Answer<'a, $ok, $error> {
            let work = self.0.$name($($arg),*);
            Box::pin(self.1.call(stringify!($name), $no_answer().into(), work))
        }
    )*};
}

impl<T: LiveStore> LiveStore for Through<T> {
    through! { store;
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
    }
}

impl<T: ReleaseState> ReleaseState for Through<T> {
    through! { store;
        live(world: &'a World) -> LiveRelease, StoreError;
        gate(world: &'a World) -> Gate, StoreError;
        close_gate(world: &'a World) -> (), StoreError;
        open_gate(world: &'a World) -> (), StoreError;
        migrate(world: &'a World, migrations: &'a [Migration]) -> (), StoreError;
        switch(world: &'a World, switch: &'a Switch) -> (), SwitchError;
    }
}

impl<T: OperationLog> OperationLog for Through<T> {
    through! { ledger;
        add_operation(operation: &'a Operation) -> (), LedgerError;
        set_step(operation: &'a OperationId, step: usize, state: &'a StepState) -> (), LedgerError;
        set_state(operation: &'a OperationId, state: OperationState) -> (), LedgerError;
        operation(id: &'a OperationId) -> Option<Operation>, LedgerError;
        open_operations() -> Vec<Operation>, LedgerError;
    }
}

impl<T: Ledger> Ledger for Through<T> {
    through! { ledger;
        save_machine(machine: &'a MachineRecord) -> (), LedgerError;
        machine(id: &'a MachineId) -> Option<MachineRecord>, LedgerError;
        machines() -> Vec<MachineRecord>, LedgerError;
        save_base(base: &'a Base) -> (), LedgerError;
        base(release: &'a ReleaseId) -> Option<Base>, LedgerError;
        bases() -> Vec<Base>, LedgerError;
        remove_base(release: &'a ReleaseId) -> (), LedgerError;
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
        save_version(version: &'a VersionRecord) -> (), LedgerError;
        save_update(update: &'a UpdateRecord) -> (), LedgerError;
        replace_update(was: Option<&'a UpdateRecord>, now: &'a UpdateRecord) -> (), LedgerError;
        update(id: &'a UpdateId) -> Option<UpdateRecord>, LedgerError;
        updates() -> Vec<UpdateRecord>, LedgerError;
    }

    fn replace_version<'a>(
        &'a self,
        was: Option<&'a VersionRecord>,
        now: &'a VersionRecord,
    ) -> Answer<'a, (), LedgerError> {
        let work = Box::pin(async move {
            self.0.replace_version(was, now).await?;
            let saved = (now.id.clone(), now.state);
            self.1.state().saved.push(saved);
            Ok(())
        });
        Box::pin(self.1.call("replace_version", ledger(), work))
    }
}

impl<T: Fleet> Fleet for Through<T> {
    through! { platform;
        build_base(release: &'a ReleaseId, app: &'a AppSource, school: &'a PointId) -> PointId, FleetError;
        workspace(from: &'a PointId) -> Lease, FleetError;
        publish(build: &'a NewBuild) -> PointId, FleetError;
        lease(world: &'a World, serves: &'a Serves) -> Lease, FleetError;
        copy_world(copy: &'a WorldCopy) -> TestWorld, FleetError;
        free_room() -> FreeRoom, FleetError;
        retire(what: &'a Retire) -> (), FleetError;
    }
}

impl<T: Workspace> Workspace for Through<T> {
    through! { platform;
        write(machine: &'a MachineId, files: &'a [SourceFile]) -> (), PlatformError;
        remove(machine: &'a MachineId, file: &'a FilePath) -> (), PlatformError;
        run(machine: &'a MachineId, command: &'a [String], limits: Limits) -> CommandResult, PlatformError;
    }

    fn read_all<'a>(
        &'a self,
        machine: &'a MachineId,
    ) -> Answer<'a, Vec<SourceFile>, PlatformError> {
        let work = Box::pin(async move {
            let mut files = self.0.read_all(machine).await?;
            if let Some(lie) = self.1.state().lie.clone() {
                files.retain(|file| file.path != lie.path);
                files.push(lie);
            }
            Ok(files)
        });
        Box::pin(self.1.call("read_all", platform(), work))
    }
}
