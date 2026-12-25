//! What virtax has with our mark, against what the ledger says (spec 01, "After a crash").
//!
//! The order is what makes it safe without a clock: first the lists, then the operations, then the rows,
//! then the live database. The plan of an operation is in the ledger before it makes anything, and its
//! rows are there before it is done. So the ledger can explain everything that a list showed before.
//!
//! Names are only tried here, never waited for, and none is held while a leftover is removed.

use super::coordinator::{Coordinator, lock};
use super::locks::Names;
use super::operations::{KIND, PUBLISH, Retirement};
use super::unfinished::input;
use crate::recover::{NotDone, Part, Pass, Thing};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use yours_core::ids::{MachineId, OperationId, PointId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{PlatformError, Seen, Tag, Which};
use yours_core::serves::World;

/// Things whose label can't be read, and which operations could have made each: those that were open
/// when it was first seen, as long as they are.
#[derive(Default)]
pub(crate) struct Unreadable(Mutex<BTreeMap<Thing, BTreeSet<OperationId>>>);

impl Unreadable {
    fn nobody_makes_it(&self, thing: &Thing, open: &BTreeSet<OperationId>) -> bool {
        let mut all = lock(&self.0);
        let could = all.entry(thing.clone()).or_insert_with(|| open.clone());
        could.retain(|id| open.contains(id));
        could.is_empty()
    }

    fn forget_all_but(&self, there: &BTreeSet<Thing>) {
        lock(&self.0).retain(|thing, _| there.contains(thing));
    }
}

/// What the lists show. What could not be listed is not in here.
#[derive(Default)]
struct Listed {
    /// Machines, disks, networks, points, in this order: a machine holds its disk and its network.
    things: Vec<(Thing, Option<Tag>)>,
    has_machines: bool,
    has_points: bool,
    is_whole: bool,
}

impl Listed {
    fn add<Id>(
        &mut self,
        part: Part,
        list: Result<Vec<Seen<Id>>, PlatformError>,
        thing: fn(Id) -> Thing,
        pass: &mut Pass,
    ) -> bool {
        match list {
            Ok(list) => {
                let list = list.into_iter().map(|one| (thing(one.id), one.tag));
                self.things.extend(list);
                true
            }
            Err(error) => {
                pass.not_done(part, error);
                false
            }
        }
    }

    fn all(&self) -> BTreeSet<Thing> {
        self.things.iter().map(|(thing, _)| thing.clone()).collect()
    }
}

/// What the ledger says about it.
struct Known {
    open: BTreeSet<OperationId>,
    /// Every text in the results of open operations: somebody still works with it.
    in_hand: BTreeSet<String>,
    /// `None`: the ledger does not know it.
    operations: BTreeMap<OperationId, Option<Operation>>,
    /// Those that are not `Gone`.
    rows: Vec<MachineRecord>,
    /// Of bases and versions.
    points: BTreeSet<PointId>,
    /// Everything that a row, a base or a version names.
    named: BTreeSet<Thing>,
}

struct Live {
    machine: Option<MachineId>,
    /// Its disk and its network have the label of the operation that made it. If this is empty, anything
    /// that the fleet did not make could be of the live database.
    made_by: BTreeSet<OperationId>,
}

impl Live {
    fn has(&self, thing: &Thing, tag: Option<&Tag>) -> bool {
        let is_it = matches!(thing, Thing::Machine(id) if Some(id) == self.machine.as_ref());
        is_it || tag.is_some_and(|tag| self.made_by.contains(&tag.operation))
    }

    fn is_unclear(&self) -> bool {
        self.made_by.is_empty()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// The ledger or the live database explains it.
    Stays,
    /// Nobody explains it, and it stays.
    Kept,
    LeftOver,
}

pub(super) fn is_of_live(row: &MachineRecord) -> bool {
    row.world == World::Live && row.purpose == Purpose::Database
}

fn texts(value: &Value, into: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => drop(into.insert(text.clone())),
        Value::Array(all) => all.iter().for_each(|one| texts(one, into)),
        Value::Object(all) => all.values().for_each(|one| texts(one, into)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

impl Coordinator {
    pub(crate) async fn compare(
        &self,
        live: &dyn LiveDatabase,
        unreadable: &Unreadable,
        pass: &mut Pass,
    ) {
        let listed = self.list_all(pass).await;
        let known = match self.read(&listed).await {
            Ok(known) => known,
            Err(error) => return pass.not_done(Part::Ledger, error),
        };
        let live = ask(live, &listed, &known, pass).await;
        let there = listed.all();
        if listed.has_machines {
            self.find_lost_machines(&known, &there, pass).await;
        }
        if listed.has_points {
            self.find_lost_points(&known, &there, pass).await;
        }
        for (thing, tag) in &listed.things {
            match self.judge(thing, tag.as_ref(), &known, &live, unreadable) {
                Verdict::Stays => {}
                Verdict::Kept => pass.kept.push(thing.clone()),
                Verdict::LeftOver => match self.remove_thing(thing).await {
                    Ok(()) => pass.removed.push(thing.clone()),
                    Err(error) => pass.not_done(Part::One(thing.clone()), error),
                },
            }
        }
        if listed.is_whole {
            unreadable.forget_all_but(&there);
        }
    }

    async fn list_all(&self, pass: &mut Pass) -> Listed {
        let (outside, ours) = (&self.outside, &Which::AllOurs);
        let mut listed = Listed::default();
        let machines = outside.machines.list(ours).await;
        listed.has_machines = listed.add(Part::Machines, machines, Thing::Machine, pass);
        let disks = outside.disks.list(ours).await;
        let has_disks = listed.add(Part::Disks, disks, Thing::Disk, pass);
        let networks = outside.networks.list(ours).await;
        let has_networks = listed.add(Part::Networks, networks, Thing::Network, pass);
        let points = outside.points.list(ours).await;
        listed.has_points = listed.add(Part::Points, points, Thing::Point, pass);
        listed.is_whole = listed.has_machines && has_disks && has_networks && listed.has_points;
        listed
    }

    /// If one question gets no answer, there is no answer at all.
    async fn read(&self, listed: &Listed) -> Result<Known, LedgerError> {
        self.load().await?;
        let ledger = &self.outside.ledger;
        let (mut open, mut in_hand) = (BTreeSet::new(), BTreeSet::new());
        for operation in ledger.open_operations().await? {
            for step in &operation.steps {
                if let StepState::Done(made) = &step.state {
                    texts(made, &mut in_hand);
                }
            }
            open.insert(operation.id);
        }
        let mut operations = BTreeMap::new();
        for tag in listed.things.iter().filter_map(|(_, tag)| tag.as_ref()) {
            if !operations.contains_key(&tag.operation) {
                let operation = ledger.operation(&tag.operation).await?;
                operations.insert(tag.operation.clone(), operation);
            }
        }
        let mut rows = ledger.machines().await?;
        rows.retain(|row| row.state != MachineState::Gone);
        let mut points = BTreeSet::new();
        for base in ledger.bases().await? {
            points.extend([base.point, base.school]);
        }
        let versions = ledger.versions().await?.into_iter();
        points.extend(versions.filter_map(|one| one.build.map(|build| build.clean_point)));
        let mut named: BTreeSet<_> = points.iter().cloned().map(Thing::Point).collect();
        for row in &rows {
            named.insert(Thing::Machine(row.id.clone()));
            named.insert(Thing::Disk(row.disk.clone()));
            named.insert(Thing::Network(row.network.clone()));
        }
        Ok(Known {
            open,
            in_hand,
            operations,
            rows,
            points,
            named,
        })
    }

    /// The first line that fits counts, as in the table of the spec.
    fn judge(
        &self,
        thing: &Thing,
        tag: Option<&Tag>,
        known: &Known,
        live: &Live,
        unreadable: &Unreadable,
    ) -> Verdict {
        if known.named.contains(thing) || live.has(thing, tag) {
            return Verdict::Stays;
        }
        // One could be the point that an update goes back to.
        let is_point = matches!(thing, Thing::Point(_));
        let could_be_live = is_point || live.is_unclear();
        let Some(tag) = tag else {
            let is_over = unreadable.nobody_makes_it(thing, &known.open);
            return if is_over && !could_be_live {
                Verdict::LeftOver
            } else {
                Verdict::Kept
            };
        };
        let operation = known
            .operations
            .get(&tag.operation)
            .and_then(Option::as_ref);
        match operation {
            Some(one) if is_open(one) => Verdict::Stays,
            Some(one) if one.kind.starts_with(KIND) => self.judge_ours(thing, one, known),
            Some(one) if one.state == OperationState::Done => Verdict::Kept,
            Some(_) | None if could_be_live => Verdict::Kept,
            Some(_) | None => Verdict::LeftOver,
        }
    }

    /// An operation of the fleet made it and has ended, and no row names it.
    fn judge_ours(&self, thing: &Thing, operation: &Operation, known: &Known) -> Verdict {
        let Thing::Point(point) = thing else {
            return Verdict::LeftOver;
        };
        if known.in_hand.contains(point.as_str()) {
            return Verdict::Stays;
        }
        let is_published = operation.kind == PUBLISH && operation.state == OperationState::Done;
        if is_published && self.is_about_to_be_saved(operation, point) {
            return Verdict::Kept;
        }
        Verdict::LeftOver
    }

    /// `publish` has its names until it has put its point into `published`.
    fn is_about_to_be_saved(&self, publish: &Operation, point: &PointId) -> bool {
        let Ok(input) = input(publish) else {
            return true;
        };
        let has_answered = self.locks.try_take(input.names).is_some();
        !has_answered || lock(&self.published).values().any(|one| one == point)
    }

    async fn remove_thing(&self, thing: &Thing) -> Result<(), PlatformError> {
        let outside = &self.outside;
        match thing {
            Thing::Machine(id) => outside.machines.remove(id).await,
            Thing::Disk(id) => outside.disks.remove(id).await,
            Thing::Network(id) => outside.networks.remove(id).await,
            Thing::Point(id) => outside.points.remove(id).await,
        }
    }

    /// A list is older than the rows, so a machine that it does not show is asked.
    async fn find_lost_machines(&self, known: &Known, there: &BTreeSet<Thing>, pass: &mut Pass) {
        for row in &known.rows {
            let thing = Thing::Machine(row.id.clone());
            if there.contains(&thing) {
                continue;
            }
            match self.outside.machines.phase(&row.id).await {
                Ok(_) => {}
                Err(PlatformError::Gone) if !is_of_live(row) => self.lose(row, pass).await,
                Err(error) => pass.not_done(Part::One(thing), error),
            }
        }
    }

    /// Whoever is on it waits for nothing any more, so nobody waits for them.
    async fn lose(&self, seen: &MachineRecord, pass: &mut Pass) {
        let what = Part::One(Thing::Machine(seen.id.clone()));
        let names = Names::of(seen);
        let held = self.locks.try_take(names.clone());
        let Some(held) = held.filter(|_| !self.unfinished.needs(&names)) else {
            return pass.not_done(what, "it is lost, and somebody works on it");
        };
        let row = match self.outside.ledger.machine(&seen.id).await {
            Ok(Some(row)) if row.state != MachineState::Gone => row,
            // Somebody has removed it meanwhile.
            Ok(_) => return,
            Err(error) => return pass.not_done(what, error),
        };
        match self.remove_with(&held, &row, Retirement::Failed).await {
            Ok(late) => {
                pass.lost_machines.push(row.id);
                if let Some(error) = late {
                    pass.not_done(Part::Operations, error);
                }
            }
            Err(error) => pass.not_done(what, error),
        }
    }

    async fn find_lost_points(&self, known: &Known, there: &BTreeSet<Thing>, pass: &mut Pass) {
        for point in &known.points {
            let thing = Thing::Point(point.clone());
            if there.contains(&thing) {
                continue;
            }
            match self.outside.points.ready(point).await {
                Ok(()) => {}
                Err(PlatformError::Gone) => pass.lost_points.push(point.clone()),
                Err(error) => pass.not_done(Part::One(thing), error),
            }
        }
    }
}

fn is_open(operation: &Operation) -> bool {
    matches!(
        operation.state,
        OperationState::Open | OperationState::Undoing
    )
}

/// Asked last: if the way back of a switch had ended when the operations were read, this is the machine
/// that it made.
async fn ask(live: &dyn LiveDatabase, listed: &Listed, known: &Known, pass: &mut Pass) -> Live {
    let machine = match live.machine().await {
        Ok(machine) => Some(machine),
        Err(error) => {
            pass.not_done(Part::LiveDatabase, error);
            None
        }
    };
    let mut made_by = BTreeSet::new();
    if let Some(machine) = &machine {
        let its = Thing::Machine(machine.clone());
        let label = listed.things.iter().find(|(thing, _)| *thing == its);
        made_by.extend(label.and_then(|(_, tag)| tag.as_ref().map(|tag| tag.operation.clone())));
        let row = known.rows.iter().find(|row| row.id == *machine);
        made_by.extend(row.map(|row| row.operation.clone()));
    }
    Live { machine, made_by }
}

impl Pass {
    fn not_done(&mut self, what: Part, why: impl ToString) {
        let why = why.to_string();
        self.not_done.push(NotDone { what, why });
    }
}
