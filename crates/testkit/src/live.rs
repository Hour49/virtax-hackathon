//! The live database in memory, with a database copy for each test world. It cannot prove locking.

use crate::app::AppRows;
use crate::build::contract_2;
use crate::fault::Faults;
use crate::lock;
use crate::school::School;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use yours_core::Answer;
use yours_core::access::{Admitted, Arrived, PersonAccess, Refusal, Role};
use yours_core::app::{AppRead, AppWrite, Contracts, Data};
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::formats::release::{ContractName, Migration, MigrationId};
use yours_core::ids::{
    ActionId, ExtraKey, FamilyId, Hash, JobId, MachineId, OperationId, PersonId, ReleaseId, RowId,
    SaveStep,
};
use yours_core::ports::app_store::AppStore;
use yours_core::ports::live::{
    AccessChange, ChangeError, CopyRecords, DataError, Gate, Job, LiveRelease, LiveStore,
    MOST_SESSIONS, Names, ReleaseState, Saved, Session, StoreError, Switch, SwitchError,
};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::time::Time;

/// The most small records of one wish and person.
const MOST_EXTRAS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LiveCall {
    Read,
    Save,
    Record,
    Role,
    Access,
    Everyone,
    Names,
    ChangeAccess,
    Session,
    Job,
    Live,
    Gate,
    CloseGate,
    OpenGate,
    Migrate,
    Switch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveFault {
    /// It fails and says so. Nothing changed, but a failed `migrate` leaves its first change.
    Fails,
    /// Only for `migrate`: the same, and the database refused the change itself.
    Refuses,
    /// No answer, and nothing changed.
    Lost,
    /// No answer, and it happened.
    LostButDone,
    /// No answer, and the commit is still on its way. Every later call that takes a lock waits for
    /// it, so it lands then. Calls that only read see the old rows until then: `read`, `record`,
    /// `access` and `everyone`.
    Late,
    /// Only for `Save`: it is let through although saves are paused, as if nobody had that rule. Everything
    /// else is checked as always, and if saves are not paused, it is a save like any other.
    ThroughThePause,
}

type ExtraId = (PersonId, FamilyId, ExtraKey);

fn extra_id(person: &PersonId, extra: &ExtraRef) -> ExtraId {
    (person.clone(), extra.family.clone(), extra.key.clone())
}

/// A save as it was asked for. The same one through the other contract is another content.
#[derive(Debug, Clone, PartialEq)]
enum Asked {
    V1(Write),
    V2(class_app_v2::Write),
    /// In the contract in which it was asked.
    App(ContractName, AppWrite),
}

/// One database.
#[derive(Debug, Clone)]
struct Database {
    live: LiveRelease,
    gate: Gate,
    migrations: Vec<MigrationId>,
    /// Release 2 has changed the data, so it can be asked in contract 2.
    is_changed: bool,
    school: School,
    /// The rows of an app package. Then the school has nobody.
    app: Option<AppRows>,
    people: BTreeMap<PersonId, PersonAccess>,
    /// The accepted small records.
    extras: BTreeMap<ExtraId, Value>,
    /// What running trials saved. `None` is a deletion.
    trials: BTreeMap<ExtraId, Option<Value>>,
    repeats: BTreeMap<(PersonId, ActionId, SaveStep), (Asked, Value)>,
}

/// A database as it was at one moment.
#[derive(Debug, Clone)]
pub struct DatabasePoint(Database);

impl DatabasePoint {
    /// The database of this release's test school, as the real one is made: the school of release 1 with the
    /// change of release 2, if it is that one. Nobody has closed its gate, and nothing was switched.
    pub fn of_the_school(release: &ReleaseId) -> Result<Self, StoreError> {
        let made = FakeLive::new(School::invented(), release.clone());
        let mut point = made.point(&World::Live)?;
        match release.as_str() {
            "release-1" => {}
            "release-2" => {
                point.0.migrations.push(contract_2().id);
                point.0.is_changed = true;
            }
            _ => {
                let why = format!("we have no tables of {release}");
                return Err(StoreError::Refused { why });
            }
        }
        Ok(point)
    }

    pub fn school(&self) -> &School {
        &self.0.school
    }

    pub fn with_gate(mut self, gate: Gate) -> Self {
        self.0.gate = gate;
        self
    }

    pub fn gate(&self) -> Gate {
        self.0.gate
    }

    pub fn release(&self) -> &ReleaseId {
        &self.0.live.release
    }

    pub fn last_switch(&self) -> Option<&OperationId> {
        self.0.live.last_switch.as_ref()
    }
}

#[derive(Default)]
struct State {
    worlds: BTreeMap<World, Database>,
    /// The databases in machines that no world has now.
    machines: BTreeMap<MachineId, Database>,
    /// A transaction that was saved, but whose answer and effect are still to come.
    late: Option<(World, Database)>,
    sessions: Vec<Session>,
    jobs: Vec<Job>,
}

impl State {
    fn land(&mut self) {
        if let Some((world, database)) = self.late.take() {
            self.worlds.insert(world, database);
        }
    }

    fn database(&self, world: &World) -> Result<&Database, StoreError> {
        self.worlds.get(world).ok_or_else(|| StoreError::Failed {
            why: format!("there is no database for {world:?}"),
        })
    }
}

/// The fake of `LiveStore` and `ReleaseState`.
#[derive(Default)]
pub struct FakeLive {
    state: Mutex<State>,
    pub faults: Faults<LiveCall, LiveFault>,
}

fn failed() -> StoreError {
    StoreError::Failed {
        why: "a planned failure".to_owned(),
    }
}

fn refused() -> StoreError {
    StoreError::Refused {
        why: "a planned refusal".to_owned(),
    }
}

fn no_answer() -> StoreError {
    StoreError::Unknown {
        why: "a planned lost answer".to_owned(),
    }
}

impl FakeLive {
    /// The live world has this school and release. The gate is open, and everyone is on the main
    /// app with the first epoch.
    pub fn new(school: School, release: ReleaseId) -> Self {
        let fake = Self::default();
        fake.add_world(World::Live, school, release);
        fake
    }

    /// Adds a world with a new database, or replaces its database.
    pub fn add_world(&self, world: World, school: School, release: ReleaseId) {
        let people = school.people.iter();
        let people = people.map(|person| (person.id.clone(), PersonAccess::new_person()));
        let extras = school.extras.iter().map(|extra| {
            let id = (
                extra.person.clone(),
                extra.family.clone(),
                extra.key.clone(),
            );
            (id, extra.value.as_json().clone())
        });
        let database = Database {
            live: LiveRelease {
                release,
                last_switch: None,
            },
            gate: Gate::Open,
            migrations: Vec::new(),
            is_changed: false,
            people: people.collect(),
            extras: extras.collect(),
            trials: BTreeMap::new(),
            repeats: BTreeMap::new(),
            app: None,
            school,
        };
        lock(&self.state).worlds.insert(world, database);
    }

    /// Adds a world with the database of an app package, or replaces its database.
    /// It has the tables of the first contract.
    pub fn add_app(
        &self,
        world: World,
        contracts: impl Into<Contracts>,
        data: &Data,
        release: ReleaseId,
    ) {
        self.add_world(world.clone(), School::nobody(), release);
        if let Some(database) = lock(&self.state).worlds.get_mut(&world) {
            let people = data
                .people()
                .map(|(id, _)| (id, PersonAccess::new_person()));
            database.people = people.collect();
            database.app = Some(AppRows::new(contracts.into(), data));
        }
    }

    /// The database as it is now, as a point of its machine would keep it. The gate is in it too.
    pub fn point(&self, world: &World) -> Result<DatabasePoint, StoreError> {
        let mut state = lock(&self.state);
        state.land();
        state.database(world).cloned().map(DatabasePoint)
    }

    /// Starts a world's database from a point: a new test world, or the way back of an update.
    pub fn start_from(&self, point: &DatabasePoint, world: World) {
        let mut state = lock(&self.state);
        state.land();
        state.worlds.insert(world, point.0.clone());
    }

    /// The world has no database any more. This is what it had.
    pub fn take_world(&self, world: &World) -> Option<DatabasePoint> {
        let mut state = lock(&self.state);
        state.land();
        state.worlds.remove(world).map(DatabasePoint)
    }

    /// This machine holds a database, and no world has it before `Connections::connect`.
    pub fn leave_in(&self, machine: MachineId, rows: DatabasePoint) {
        lock(&self.state).machines.insert(machine, rows.0);
    }

    /// What `leave_in` left there.
    pub fn take_from(&self, machine: &MachineId) -> Option<DatabasePoint> {
        lock(&self.state)
            .machines
            .remove(machine)
            .map(DatabasePoint)
    }

    /// The database changes that are in place.
    pub fn migrations(&self, world: &World) -> Result<Vec<MigrationId>, StoreError> {
        Ok(lock(&self.state).database(world)?.migrations.clone())
    }

    /// Changes the school past all rules, to set up a test.
    pub fn change_school(
        &self,
        world: &World,
        change: impl FnOnce(&mut School),
    ) -> Result<(), StoreError> {
        self.transaction(None, world, |database| {
            change(&mut database.school);
            Ok(())
        })
    }

    /// All or nothing: `change` works on a copy, which replaces the database at the end.
    fn transaction<T, E: From<StoreError>>(
        &self,
        call: Option<LiveCall>,
        world: &World,
        change: impl FnOnce(&mut Database) -> Result<T, E>,
    ) -> Result<T, E> {
        let fault = call.and_then(|call| self.faults.take(&call));
        match fault {
            Some(LiveFault::Fails | LiveFault::Refuses) => return Err(failed().into()),
            Some(LiveFault::Lost) => return Err(no_answer().into()),
            None | Some(LiveFault::LostButDone | LiveFault::Late | LiveFault::ThroughThePause) => {}
        }
        let mut state = lock(&self.state);
        state.land();
        let mut copy = state.database(world)?.clone();
        let is_through = call == Some(LiveCall::Save) && fault == Some(LiveFault::ThroughThePause);
        let gate = copy.gate;
        if is_through {
            copy.gate = Gate::Open;
        }
        let answer = change(&mut copy)?;
        if is_through {
            copy.gate = gate;
        }
        if fault == Some(LiveFault::Late) {
            state.late = Some((world.clone(), copy));
        } else {
            state.worlds.insert(world.clone(), copy);
        }
        match fault {
            None => Ok(answer),
            Some(_) if is_through => Ok(answer),
            Some(_) => Err(no_answer().into()),
        }
    }

    /// Reads without a lock, so it sees the rows as they were before a late commit.
    fn plain_read<T, E: From<StoreError>>(
        &self,
        call: LiveCall,
        world: &World,
        read: impl FnOnce(&Database) -> Result<T, E>,
    ) -> Result<T, E> {
        self.check_read(call)?;
        read(lock(&self.state).database(world)?)
    }

    fn check_read(&self, call: LiveCall) -> Result<(), StoreError> {
        match self.faults.take(&call) {
            None => Ok(()),
            Some(LiveFault::Fails | LiveFault::Refuses) => Err(failed()),
            Some(
                LiveFault::Lost
                | LiveFault::LostButDone
                | LiveFault::Late
                | LiveFault::ThroughThePause,
            ) => Err(no_answer()),
        }
    }

    /// For sessions and jobs. They are in the live database only.
    fn global<T>(
        &self,
        call: LiveCall,
        change: impl FnOnce(&mut State) -> T,
    ) -> Result<T, StoreError> {
        let fault = self.faults.take(&call);
        match fault {
            Some(LiveFault::Fails | LiveFault::Refuses) => return Err(failed()),
            Some(LiveFault::Lost) => return Err(no_answer()),
            None | Some(LiveFault::LostButDone | LiveFault::Late | LiveFault::ThroughThePause) => {}
        }
        let mut state = lock(&self.state);
        state.database(&World::Live)?;
        let answer = change(&mut state);
        match fault {
            None => Ok(answer),
            Some(_) => Err(no_answer()),
        }
    }
}

fn number(row: &Value) -> Option<RowId> {
    row.get("id")?.as_u64()?.try_into().ok()
}

impl Database {
    /// Line 5 of the access decision, with this database's rows.
    fn admit<'a>(&self, from: &'a Arrived, now: Time) -> Result<Admitted<'a>, Refusal> {
        let access = self.people.get(from.person()).ok_or(Refusal::NotCurrent)?;
        from.admit(access, &self.live.release, now)
    }

    fn read(&self, from: &Arrived, read: &Read, now: Time) -> Result<Value, Refusal> {
        let admitted = self.admit(from, now)?;
        admitted.may_read(read)?;
        let Read::Extra(extra) = read else {
            return self.school.read(from.person(), read, now);
        };
        let value = self.extra(from.person(), extra, admitted.is_trial());
        Ok(match value {
            Some(value) => json!({ "found": true, "value": value }),
            None => json!({ "found": false }),
        })
    }

    /// A trial sees what it saved, then the records of the old wish that a yes would copy, then the
    /// accepted ones.
    fn extra(&self, person: &PersonId, extra: &ExtraRef, is_trial: bool) -> Option<&Value> {
        let id = extra_id(person, extra);
        if is_trial {
            if let Some(tried) = self.trials.get(&id) {
                return tried.as_ref();
            }
            let copies = self.copies(person);
            let old = copies.filter(|copies| copies.to == extra.family);
            let old = old.and_then(|copies| {
                let old = (person.clone(), copies.from.clone(), extra.key.clone());
                self.extras.get(&old)
            });
            if old.is_some() {
                return old;
            }
        }
        self.extras.get(&id)
    }

    fn copies(&self, person: &PersonId) -> Option<&CopyRecords> {
        self.people.get(person)?.stored_trial()?.copies.as_ref()
    }

    fn save(
        &mut self,
        from: &Arrived,
        step: SaveStep,
        asked: &Asked,
        now: Time,
    ) -> Result<Saved, DataError> {
        if self.gate == Gate::Closed {
            return Err(DataError::GateClosed);
        }
        let admitted = self.admit(from, now).map_err(DataError::Refused)?;
        let person = from.person();
        let write = &match asked {
            Asked::V1(write) => write.clone(),
            Asked::V2(_) if !self.is_changed => {
                return Err(DataError::Refused(Refusal::OperationNotAllowed));
            }
            Asked::V2(write) => write.in_v1(),
            Asked::App(..) => return Err(DataError::Refused(Refusal::OperationNotAllowed)),
        };
        let is_teacher_only = matches!(
            asked,
            Asked::V2(class_app_v2::Write::CreateMessage(new)) if new.teacher_only
        );
        admitted.may_write(write).map_err(DataError::Refused)?;
        self.school
            .may_write(person, write)
            .map_err(DataError::Refused)?;
        if is_teacher_only {
            let may = self.school.may_be_teacher_only(person);
            may.map_err(DataError::Refused)?;
        }

        let key = (person.clone(), from.action().clone(), step);
        if let Some((before, answer)) = self.repeats.get(&key) {
            return if before == asked {
                Ok(Saved::Before(answer.clone()))
            } else {
                Err(DataError::OtherContent)
            };
        }
        let answer = match write {
            Write::PutExtra(extra, value) => {
                let value = value.as_json();
                self.set_extra(person, extra, Some(value.clone()), admitted.is_trial())
                    .map(|()| json!({ "value": value }))
            }
            Write::DeleteExtra(extra) => self
                .set_extra(person, extra, None, admitted.is_trial())
                .map(|()| Value::Null),
            Write::CreateAssignment(_) | Write::CreateSubmission(_) | Write::CreateMessage(_) => {
                self.school.write(person, write, now)
            }
        }
        .map_err(DataError::Refused)?;
        if is_teacher_only {
            self.school.teacher_only.extend(number(&answer));
        }
        let answer = match asked {
            Asked::V1(_) => answer,
            Asked::V2(_) | Asked::App(..) => self.in_v2(answer),
        };
        self.repeats.insert(key, (asked.clone(), answer.clone()));
        Ok(Saved::Now(answer))
    }

    fn app(&self) -> Result<&AppRows, StoreError> {
        self.app.as_ref().ok_or_else(|| StoreError::Failed {
            why: "this database has the class app".to_owned(),
        })
    }

    fn read_app(
        &self,
        from: &Arrived,
        contract: &ContractName,
        asked: &AppRead,
        now: Time,
    ) -> Result<Value, DataError> {
        let app = self.app()?;
        let admitted = self.admit(from, now).map_err(DataError::Refused)?;
        let way = app.way(contract).map_err(DataError::Refused)?;
        let not_there = DataError::Refused(Refusal::OperationNotAllowed);
        let answer = match &way.read(asked).ok_or(not_there)? {
            AppRead::Me => app.me(from.person(), now),
            AppRead::List(asked) => app.list(from.person(), asked),
            AppRead::Extra(extra) => {
                let may = admitted.may_read(&Read::Extra(extra.clone()));
                may.map(
                    |()| match self.extra(from.person(), extra, admitted.is_trial()) {
                        Some(value) => json!({ "found": true, "value": value }),
                        None => json!({ "found": false }),
                    },
                )
            }
        };
        let answer = answer.map(|answer| way.read_answer(asked, answer));
        answer.map_err(DataError::Refused)
    }

    fn save_app(
        &mut self,
        from: &Arrived,
        step: SaveStep,
        contract: &ContractName,
        sent: &AppWrite,
        now: Time,
    ) -> Result<Saved, DataError> {
        if self.gate == Gate::Closed {
            return Err(DataError::GateClosed);
        }
        let admitted = self.admit(from, now).map_err(DataError::Refused)?;
        let is_trial = admitted.is_trial();
        let person = from.person();
        let way = self.app()?.way(contract).map_err(DataError::Refused)?;
        let not_there = DataError::Refused(Refusal::OperationNotAllowed);
        let write = &way.write(sent).ok_or(not_there)?;
        let facts = match write {
            AppWrite::Change(asked) => {
                admitted.may_change_the_app().map_err(DataError::Refused)?;
                Some(
                    self.app()?
                        .allowed(person, asked, now)
                        .map_err(DataError::Refused)?,
                )
            }
            AppWrite::PutExtra(extra, value) => {
                let record = Write::PutExtra(extra.clone(), value.clone());
                admitted.may_write(&record).map_err(DataError::Refused)?;
                None
            }
            AppWrite::DeleteExtra(extra) => {
                let record = Write::DeleteExtra(extra.clone());
                admitted.may_write(&record).map_err(DataError::Refused)?;
                None
            }
        };
        let key = (person.clone(), from.action().clone(), step);
        let asked = Asked::App(contract.clone(), sent.clone());
        if let Some((before, answer)) = self.repeats.get(&key) {
            return if *before == asked {
                Ok(Saved::Before(answer.clone()))
            } else {
                Err(DataError::OtherContent)
            };
        }
        let answer = match (write, facts, &mut self.app) {
            (AppWrite::Change(asked), Some(facts), Some(app)) => {
                app.change(person, asked, &facts, now)?
            }
            (AppWrite::PutExtra(extra, value), _, _) => {
                let value = value.as_json();
                let put = self.set_extra(person, extra, Some(value.clone()), is_trial);
                put.map_err(DataError::Refused)?;
                json!({ "value": value })
            }
            (AppWrite::DeleteExtra(extra), _, _) => {
                let deleted = self.set_extra(person, extra, None, is_trial);
                deleted.map_err(DataError::Refused)?;
                Value::Null
            }
            (AppWrite::Change(_), _, _) => {
                return Err(DataError::Refused(Refusal::OperationNotAllowed));
            }
        };
        let way = self.app()?.way(contract).map_err(DataError::Refused)?;
        let answer = way.saved_answer(sent, answer);
        self.repeats.insert(key, (asked, answer.clone()));
        Ok(Saved::Now(answer))
    }

    fn read_v2(&self, from: &Arrived, read: &Read, now: Time) -> Result<Value, Refusal> {
        let mut answer = self.read(from, read, now)?;
        if !self.is_changed {
            return Err(Refusal::OperationNotAllowed);
        }
        // Small records and the person have no such list.
        if let Some(Value::Array(items)) = answer.get_mut("items") {
            for item in items {
                *item = self.in_v2(item.take());
            }
        }
        Ok(answer)
    }

    /// A row of contract 1 as contract 2 shows it.
    fn in_v2(&self, mut row: Value) -> Value {
        let is_teacher_only = number(&row).is_some_and(|id| self.school.teacher_only.contains(&id));
        if let Value::Object(fields) = &mut row {
            if let Some(time) = fields.remove("deadline") {
                fields.insert("due_at".to_owned(), time);
            }
            if fields.contains_key("sent_at") {
                fields.insert("teacher_only".to_owned(), is_teacher_only.into());
            }
        }
        row
    }

    fn set_extra(
        &mut self,
        person: &PersonId,
        extra: &ExtraRef,
        value: Option<Value>,
        is_trial: bool,
    ) -> Result<(), Refusal> {
        let id = extra_id(person, extra);
        let before = self.count_extras(person, &extra.family, is_trial);
        if is_trial {
            self.trials.insert(id, value);
        } else if let Some(value) = value {
            self.extras.insert(id, value);
        } else {
            self.extras.remove(&id);
        }
        // A trial can be over the limit, because the current version goes on saving. What adds no
        // record is fine then, above all a deletion.
        let after = self.count_extras(person, &extra.family, is_trial);
        if after > before && after > MOST_EXTRAS {
            return Err(Refusal::AppRule);
        }
        Ok(())
    }

    /// In a trial, counted as if the person said yes now.
    fn count_extras(&self, person: &PersonId, family: &FamilyId, is_trial: bool) -> usize {
        let of = |id: &ExtraId, family: &FamilyId| id.0 == *person && id.1 == *family;
        let keys = |family: &FamilyId| {
            let its = self.extras.keys().filter(|id| of(id, family));
            its.map(|id| id.2.clone()).collect::<BTreeSet<_>>()
        };
        let mut left = keys(family);
        if is_trial {
            let copies = self.copies(person).filter(|copies| copies.to == *family);
            left.extend(copies.map(|copies| keys(&copies.from)).unwrap_or_default());
            for (id, value) in self.trials.iter().filter(|(id, _)| of(id, family)) {
                match value {
                    Some(_) => left.insert(id.2.clone()),
                    None => left.remove(&id.2),
                };
            }
        }
        left.len()
    }

    fn has_too_many_records(&self, person: &PersonId) -> bool {
        let mut counts: BTreeMap<&FamilyId, usize> = BTreeMap::new();
        for (_, family, _) in self.extras.keys().filter(|id| id.0 == *person) {
            *counts.entry(family).or_default() += 1;
        }
        counts.values().any(|count| *count > MOST_EXTRAS)
    }

    fn change_access(
        &mut self,
        person: &PersonId,
        change: &AccessChange,
        now: Time,
    ) -> Result<PersonAccess, ChangeError> {
        if self.gate == Gate::Closed {
            return Err(ChangeError::GateClosed);
        }
        let access = self.people.get(person).ok_or(ChangeError::NoSuchPerson)?;
        let access = match change {
            AccessChange::StartTrial {
                version,
                until,
                copies,
            } => access.start_trial(version.clone(), copies.clone(), *until, now)?,
            AccessChange::Accept { epoch } => {
                let accepted = access.accept_trial(*epoch, now)?;
                let copies = access.stored_trial().and_then(|trial| trial.copies.clone());
                self.copy_records(person, copies.as_ref());
                self.promote_trial(person);
                if self.has_too_many_records(person) {
                    return Err(ChangeError::TooManyRecords);
                }
                accepted
            }
            AccessChange::EndTrial { epoch } => access.end_trial(*epoch)?,
            AccessChange::MoveTo(version) => access.move_to(version.clone())?,
        };
        self.trials.retain(|id, _| id.0 != *person);
        self.people.insert(person.clone(), access.clone());
        Ok(access)
    }

    fn copy_records(&mut self, person: &PersonId, copy: Option<&CopyRecords>) {
        let Some(copy) = copy else { return };
        let mine = self.extras.iter();
        let mine = mine.filter(|(id, _)| id.0 == *person && id.1 == copy.from);
        let copies: Vec<_> = mine
            .map(|(id, value)| ((id.0.clone(), copy.to.clone(), id.2.clone()), value.clone()))
            .collect();
        self.extras.extend(copies);
    }

    fn promote_trial(&mut self, person: &PersonId) {
        for (id, value) in self.trials.iter().filter(|(id, _)| id.0 == *person) {
            match value {
                Some(value) => self.extras.insert(id.clone(), value.clone()),
                None => self.extras.remove(id),
            };
        }
    }

    fn switch(&mut self, switch: &Switch) -> Result<(), SwitchError> {
        if self.live.release != switch.from {
            return Err(SwitchError::OtherRelease);
        }
        if self.gate == Gate::Open {
            return Err(SwitchError::GateOpen);
        }
        let plan: BTreeMap<&PersonId, &AppVersion> =
            switch.people.iter().map(|(id, to)| (id, to)).collect();
        if plan.len() != switch.people.len() || !plan.keys().copied().eq(self.people.keys()) {
            return Err(SwitchError::PeopleMissing);
        }
        for (person, version) in &switch.people {
            if let Some(access) = self.people.get_mut(person) {
                let moved = access.move_to(version.clone());
                *access = moved.map_err(|error| StoreError::Damaged {
                    why: error.to_string(),
                })?;
            }
        }
        self.trials.clear();
        self.live = LiveRelease {
            release: switch.to.clone(),
            last_switch: Some(switch.operation.clone()),
        };
        Ok(())
    }
}

impl Names for FakeLive {
    fn names<'a>(&'a self, world: &'a World) -> Answer<'a, BTreeMap<PersonId, String>, StoreError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Names, world, |database| {
                let people = database.school.people.iter();
                let people = people.map(|one| (one.id.clone(), one.name.clone()));
                let names: BTreeMap<_, _> = match &database.app {
                    Some(app) => app.names(),
                    None => people.collect(),
                };
                if names.is_empty() {
                    let why = "there is nobody in the school".to_owned();
                    return Err(StoreError::Damaged { why });
                }
                Ok(names)
            })
        })
    }
}

impl AppStore for FakeLive {
    fn made_for<'a>(&'a self, world: &'a World) -> Answer<'a, Hash, StoreError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Read, world, |database| {
                Ok(database.app()?.contract_hash())
            })
        })
    }

    fn read_app<'a>(
        &'a self,
        from: &'a Arrived,
        contract: &'a ContractName,
        read: &'a AppRead,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Read, from.world(), |database| {
                database.read_app(from, contract, read, now)
            })
        })
    }

    fn save_app<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        contract: &'a ContractName,
        write: &'a AppWrite,
        now: Time,
    ) -> Answer<'a, Saved, DataError> {
        Box::pin(async move {
            self.transaction(Some(LiveCall::Save), from.world(), |database| {
                database.save_app(from, step, contract, write, now)
            })
        })
    }
}

impl LiveStore for FakeLive {
    fn read<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a Read,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Read, from.world(), |database| {
                database.read(from, read, now).map_err(DataError::Refused)
            })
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
            self.transaction(Some(LiveCall::Save), from.world(), |database| {
                database.save(from, step, &Asked::V1(write.clone()), now)
            })
        })
    }

    fn read_v2<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a class_app_v2::Read,
        now: Time,
    ) -> Answer<'a, Value, DataError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Read, from.world(), |database| {
                let answer = database.read_v2(from, read, now);
                answer.map_err(DataError::Refused)
            })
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
            self.transaction(Some(LiveCall::Save), from.world(), |database| {
                database.save(from, step, &Asked::V2(write.clone()), now)
            })
        })
    }

    fn record<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Record, world, |database| {
                Ok(database.extras.get(&extra_id(person, record)).cloned())
            })
        })
    }

    fn records<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        family: &'a FamilyId,
    ) -> Answer<'a, Vec<ExtraKey>, StoreError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Record, world, |database| {
                let ids = database.extras.keys();
                let its = ids.filter(|(who, of, _)| who == person && of == family);
                Ok(its.map(|(_, _, key)| key.clone()).collect())
            })
        })
    }

    fn role<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<Role>, StoreError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Role, world, |database| {
                let Some(app) = &database.app else {
                    return Ok(database.school.role(person));
                };
                Ok(app.roles_of(person).map(|words| Role::of(&words)))
            })
        })
    }

    fn access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
    ) -> Answer<'a, Option<PersonAccess>, StoreError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Access, world, |database| {
                Ok(database.people.get(person).cloned())
            })
        })
    }

    fn everyone<'a>(
        &'a self,
        world: &'a World,
    ) -> Answer<'a, Vec<(PersonId, PersonAccess)>, StoreError> {
        Box::pin(async move {
            self.plain_read(LiveCall::Everyone, world, |database| {
                Ok(database.people.clone().into_iter().collect())
            })
        })
    }

    fn change_access<'a>(
        &'a self,
        world: &'a World,
        person: &'a PersonId,
        change: &'a AccessChange,
        now: Time,
    ) -> Answer<'a, PersonAccess, ChangeError> {
        Box::pin(async move {
            self.transaction(Some(LiveCall::ChangeAccess), world, |database| {
                database.change_access(person, change, now)
            })
        })
    }

    fn add_session<'a>(&'a self, session: &'a Session) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            self.global(LiveCall::Session, |state| {
                state.sessions.push(session.clone());
                let of_them = |(_, one): &(usize, &Session)| one.person == session.person;
                let theirs = state.sessions.iter().enumerate().filter(of_them);
                let oldest = theirs.clone().min_by_key(|(_, one)| one.until);
                if let Some((oldest, _)) = oldest.filter(|_| theirs.count() > MOST_SESSIONS) {
                    state.sessions.remove(oldest);
                }
            })
        })
    }

    fn session<'a>(
        &'a self,
        key: &'a Secret<String>,
        now: Time,
    ) -> Answer<'a, Option<Session>, StoreError> {
        Box::pin(async move {
            self.global(LiveCall::Session, |state| {
                let mut sessions = state.sessions.iter();
                let fits = |one: &&Session| one.key.expose() == key.expose() && now < one.until;
                sessions.find(fits).cloned()
            })
        })
    }

    fn end_session<'a>(&'a self, key: &'a Secret<String>) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            self.global(LiveCall::Session, |state| {
                let ends = |one: &Session| one.key.expose() == key.expose();
                state.sessions.retain(|one| !ends(one));
            })
        })
    }

    fn add_job<'a>(&'a self, job: &'a Job) -> Answer<'a, (), StoreError> {
        Box::pin(async move { self.global(LiveCall::Job, |state| state.jobs.push(job.clone())) })
    }

    fn waiting_jobs(&self) -> Answer<'_, Vec<Job>, StoreError> {
        Box::pin(async move { self.global(LiveCall::Job, |state| state.jobs.clone()) })
    }

    fn finish_job<'a>(&'a self, job: &'a JobId) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            self.global(LiveCall::Job, |state| {
                state.jobs.retain(|one| one.id != *job)
            })
        })
    }
}

impl ReleaseState for FakeLive {
    fn live<'a>(&'a self, world: &'a World) -> Answer<'a, LiveRelease, StoreError> {
        Box::pin(async move {
            self.check_read(LiveCall::Live)?;
            self.transaction(None, world, |database| Ok(database.live.clone()))
        })
    }

    fn gate<'a>(&'a self, world: &'a World) -> Answer<'a, Gate, StoreError> {
        Box::pin(async move {
            self.check_read(LiveCall::Gate)?;
            self.transaction(None, world, |database| Ok(database.gate))
        })
    }

    fn close_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            self.transaction(Some(LiveCall::CloseGate), world, |database| {
                database.gate = Gate::Closed;
                Ok(())
            })
        })
    }

    fn open_gate<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            self.transaction(Some(LiveCall::OpenGate), world, |database| {
                database.gate = Gate::Open;
                Ok(())
            })
        })
    }

    fn migrate<'a>(
        &'a self,
        world: &'a World,
        migrations: &'a [Migration],
    ) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            let fault = self.faults.take(&LiveCall::Migrate);
            let done = match fault {
                Some(LiveFault::Lost) => return Err(no_answer()),
                Some(LiveFault::Fails | LiveFault::Refuses) => {
                    migrations.get(..1).unwrap_or_default()
                }
                None
                | Some(LiveFault::LostButDone | LiveFault::Late | LiveFault::ThroughThePause) => {
                    migrations
                }
            };
            self.transaction(None, world, |database| {
                let names = done.iter().map(|migration| migration.id.clone());
                database.migrations.extend(names);
                let change = contract_2().sha256;
                database.is_changed |= done.iter().any(|one| one.sha256 == change);
                match &mut database.app {
                    Some(app) => done.iter().try_for_each(|one| app.migrate(one)),
                    None => Ok(()),
                }
            })?;
            match fault {
                None => Ok(()),
                Some(LiveFault::Fails) => Err(failed()),
                Some(LiveFault::Refuses) => Err(refused()),
                Some(_) => Err(no_answer()),
            }
        })
    }

    fn switch<'a>(&'a self, world: &'a World, switch: &'a Switch) -> Answer<'a, (), SwitchError> {
        Box::pin(async move {
            self.transaction(Some(LiveCall::Switch), world, |database| {
                database.switch(switch)
            })
        })
    }
}
