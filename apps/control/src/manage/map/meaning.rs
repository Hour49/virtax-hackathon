//! What the facts mean. Plain decisions, and nothing is asked here.

use super::read::Facts;
use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{FamilyId, ReleaseId, VersionId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::platform::Room;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord, VersionResult, WishState};
use yours_updates::plan::{Doubt, doubt};
use yours_updates::run::{AfterFailure, Stands};

/// How a machine is, as the map shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Awake,
    Moving,
    Asleep,
    NoAnswer,
}

impl Kind {
    /// `None`: it is gone.
    pub fn of(state: MachineState) -> Option<Self> {
        match state {
            MachineState::Running => Some(Self::Awake),
            MachineState::Sleeping => Some(Self::Asleep),
            MachineState::Starting
            | MachineState::Waking
            | MachineState::Draining
            | MachineState::Retiring => Some(Self::Moving),
            MachineState::Unknown => Some(Self::NoAnswer),
            MachineState::Gone => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Making,
    Ready,
    CannotStart,
    /// Only a machine of it is left.
    Ended,
}

/// How a wish stands in the update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Waits,
    Tested,
    /// The last try failed, and another one comes.
    TestedAgain,
    Passed,
    /// A person decides.
    Differs,
    Failed,
    /// The owner said no, and its check proves nothing.
    LeftBehind,
    ParentFailed,
    Unsure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Parent {
    Main,
    /// The number of the wish.
    Wish(u32),
    /// What it is built on isn't on the map, or is built on this wish itself. It stands at the main app.
    Lost,
}

pub(super) struct Wish<'a> {
    pub number: u32,
    /// The build that people get.
    pub row: &'a VersionRecord,
    pub stage: Stage,
    pub parent: Parent,
    pub machines: Vec<&'a MachineRecord>,
    /// Its place in the new tree.
    pub next: Option<Next<'a>>,
}

pub(super) struct Next<'a> {
    pub result: Outcome,
    /// What a person has to decide, or has decided.
    pub doubt: Option<Doubt>,
    pub machines: Vec<&'a MachineRecord>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Counts {
    pub awake: usize,
    pub asleep: usize,
    pub moving: usize,
    pub no_answer: usize,
    /// How many of them are in a test world or build a change.
    pub tests: usize,
}

pub(super) struct Map<'a> {
    /// By number.
    pub wishes: Vec<Wish<'a>>,
    pub live: Option<&'a ReleaseId>,
    pub update: Option<&'a UpdateRecord>,
    /// Is there a second tree?
    pub has_next: bool,
    /// `false`: the update has results, and we could not read them.
    pub knows_results: bool,
    /// The machines of the live main app, and those of the new one before the switch.
    pub main: Vec<&'a MachineRecord>,
    pub next_main: Vec<&'a MachineRecord>,
    /// Of the live system.
    pub databases: Vec<&'a MachineRecord>,
    /// Every machine that is nowhere else.
    pub others: Vec<&'a MachineRecord>,
    pub counts: Counts,
    pub room: Option<Room>,
}

impl Map<'_> {
    /// The live database says that the new release of this update is live.
    pub fn has_switched(&self) -> bool {
        let to = self.update.map(|update| &update.to);
        to.is_some() && to == self.live
    }

    /// How many wishes work with the new release, and how many are carried over.
    pub fn carried(&self) -> (usize, usize) {
        let results = self.wishes.iter().filter_map(|wish| wish.next.as_ref());
        let results: Vec<_> = results.map(|next| next.result).collect();
        let passed = results.iter().filter(|one| **one == Outcome::Passed);
        (passed.count(), results.len())
    }
}

/// All rows of a wish, oldest first.
struct Family<'a> {
    number: u32,
    rows: Vec<&'a VersionRecord>,
}

pub(super) fn of(facts: &Facts) -> Map<'_> {
    let families = families(&facts.versions);
    let update = facts.update.as_ref();
    let has_next = update.is_some_and(|update| is_before_the_switch(update.state));
    let mut machines = by_version(&facts.machines);

    let mut wishes: Vec<_> = families
        .iter()
        .filter_map(|family| wish(family, update, facts.results.as_deref(), &mut machines))
        .collect();
    join(&mut wishes, &families);
    if let (true, Some(update)) = (has_next, update) {
        for wish in &mut wishes {
            grow(wish, &families, update, facts.results.as_deref());
        }
    }

    let mut map = Map {
        wishes,
        live: facts.live.as_ref(),
        update,
        has_next,
        knows_results: facts.results.is_some(),
        main: vec![],
        next_main: vec![],
        databases: vec![],
        others: machines.into_values().flatten().collect(),
        counts: counts(&facts.machines),
        room: facts.room,
    };
    for machine in &facts.machines {
        place(&mut map, machine);
    }
    map
}

fn is_before_the_switch(state: UpdateState) -> bool {
    match state {
        UpdateState::Planned
        | UpdateState::Copied
        | UpdateState::Migrated
        | UpdateState::VersionsTested
        | UpdateState::Ready
        | UpdateState::Switching => true,
        UpdateState::Done | UpdateState::Stopped => false,
    }
}

/// The number of a wish is the place of its family among all families, so it never changes.
fn families(versions: &[VersionRecord]) -> Vec<Family<'_>> {
    let mut places = BTreeMap::<&FamilyId, usize>::new();
    let mut families = Vec::<Family<'_>>::new();
    for row in versions {
        let place = *places.entry(&row.family).or_insert(families.len());
        match families.get_mut(place) {
            Some(family) => family.rows.push(row),
            None => families.push(Family {
                number: u32::try_from(place + 1).unwrap_or(u32::MAX),
                rows: vec![row],
            }),
        }
    }
    families
}

/// The machines that serve a wish, by version.
fn by_version(machines: &[MachineRecord]) -> BTreeMap<VersionId, Vec<&MachineRecord>> {
    let mut all = BTreeMap::<_, Vec<_>>::new();
    for machine in machines {
        if let Some(AppVersion::Wish(id)) = app(machine).map(Serves::app_version) {
            all.entry(id).or_default().push(machine);
        }
    }
    all
}

fn app(machine: &MachineRecord) -> Option<&Serves> {
    match &machine.purpose {
        Purpose::App(serves) => Some(serves),
        Purpose::Database | Purpose::Workspace { .. } => None,
    }
}

/// `None`: it is over, and nothing of it is left. All its machines come out of `machines`.
fn wish<'a>(
    family: &Family<'a>,
    update: Option<&UpdateRecord>,
    results: Option<&[Stands]>,
    machines: &mut BTreeMap<VersionId, Vec<&'a MachineRecord>>,
) -> Option<Wish<'a>> {
    let row = the_one_people_get(family, update, results)?;
    let own = family
        .rows
        .iter()
        .filter_map(|row| machines.remove(&row.id));
    let own: Vec<_> = own.flatten().collect();
    let stage = stage(row).or((!own.is_empty()).then_some(Stage::Ended))?;
    Some(Wish {
        number: family.number,
        row,
        stage,
        parent: Parent::Main,
        machines: own,
        next: None,
    })
}

fn the_one_people_get<'a>(
    family: &Family<'a>,
    update: Option<&UpdateRecord>,
    results: Option<&[Stands]>,
) -> Option<&'a VersionRecord> {
    let rows = |is_new: bool| {
        let fits = move |row: &&&VersionRecord| match update {
            Some(update) => is_of(row, &update.to) == is_new,
            None => !is_new,
        };
        let rows = family.rows.iter().filter(fits).copied();
        rows.collect::<Vec<_>>()
    };
    let last = |rows: &[&'a VersionRecord]| {
        let built = rows.iter().rfind(|row| row.build.is_some());
        built.or(rows.last()).copied()
    };
    let has_passed = || {
        let used = last(&rows(false))?;
        let stands = results?.iter().find(|one| one.version == used.id)?;
        Some(stands.result == Some(VersionResult::Passed))
    };
    let wanted = match update.map(|update| update.state) {
        // Without a result, nobody was tested here, or we can't read it. Then the last build counts.
        Some(UpdateState::Done) => match has_passed() {
            Some(has_passed) => rows(has_passed),
            None => vec![],
        },
        _ => rows(false),
    };
    last(&wanted).or_else(|| last(&family.rows))
}

fn is_of(row: &VersionRecord, release: &ReleaseId) -> bool {
    row.build
        .as_ref()
        .is_some_and(|build| build.release == *release)
}

fn stage(row: &VersionRecord) -> Option<Stage> {
    match row.state {
        WishState::Asked
        | WishState::Sorted
        | WishState::Building
        | WishState::Checking
        | WishState::Trying => Some(Stage::Making),
        WishState::Accepted | WishState::Live if row.build.is_none() => None,
        WishState::Accepted | WishState::Live if row.cannot_start => Some(Stage::CannotStart),
        WishState::Accepted | WishState::Live => Some(Stage::Ready),
        WishState::NotBuilt | WishState::Refused => None,
    }
}

/// Gives each wish its parent. All of them hang together at the main app then, also in a damaged ledger.
fn join(wishes: &mut [Wish<'_>], families: &[Family<'_>]) {
    let ids = families.iter().flat_map(|family| {
        let number = family.number;
        family.rows.iter().map(move |row| (&row.id, number))
    });
    let ids: BTreeMap<_, _> = ids.collect();
    let shown: BTreeSet<_> = wishes.iter().map(|wish| wish.number).collect();
    let mut parents = BTreeMap::new();
    for wish in wishes.iter() {
        let parent = match &wish.row.parent {
            AppVersion::Main => Parent::Main,
            AppVersion::Wish(id) => {
                let number = ids.get(id).filter(|number| shown.contains(number));
                number.map_or(Parent::Lost, |number| Parent::Wish(*number))
            }
        };
        parents.insert(wish.number, parent);
    }
    // Whoever is reached from itself lets go. One is enough to open a circle.
    for wish in wishes {
        let mut at = wish.number;
        for _ in 0..parents.len() {
            match parents.get(&at) {
                Some(Parent::Wish(parent)) => at = *parent,
                _ => break,
            }
            if at == wish.number {
                parents.insert(wish.number, Parent::Lost);
                break;
            }
        }
        wish.parent = parents.get(&wish.number).copied().unwrap_or(Parent::Lost);
    }
}

/// The place of the wish in the new tree, if it has one, with the machines that test it.
///
/// The wish can have two builds in one update: if a twig stays behind, the old one is kept for it. Only the result of
/// the build that people get speaks for the wish.
fn grow(
    wish: &mut Wish<'_>,
    families: &[Family<'_>],
    update: &UpdateRecord,
    results: Option<&[Stands]>,
) {
    let family = families.iter().find(|family| family.number == wish.number);
    let rows = family
        .map(|family| family.rows.as_slice())
        .unwrap_or_default();
    let result = match update.state {
        // Nobody knows yet which ones come along, so every wish that people can use waits.
        UpdateState::Planned | UpdateState::Copied => {
            (wish.stage == Stage::Ready).then_some((Outcome::Waits, None))
        }
        UpdateState::Migrated
        | UpdateState::VersionsTested
        | UpdateState::Ready
        | UpdateState::Switching
        | UpdateState::Done
        | UpdateState::Stopped => {
            let mut results = results.into_iter().flatten();
            let one = results.find(|one| one.version == wish.row.id);
            one.map(|one| {
                let row = update.versions.get(&one.version);
                (how(one, update), row.and_then(doubt))
            })
        }
    };
    let Some((result, doubt)) = result else {
        return;
    };
    let new = rows.iter().filter(|row| is_of(row, &update.to));
    let new: BTreeSet<_> = new.map(|row| &row.id).collect();
    let tests = |machine: &&MachineRecord| {
        let version = app(machine).map(Serves::app_version);
        let is_new = matches!(version, Some(AppVersion::Wish(id)) if new.contains(&id));
        is_new || is_test(machine)
    };
    let (machines, own) = std::mem::take(&mut wish.machines)
        .into_iter()
        .partition(tests);
    wish.machines = own;
    wish.next = Some(Next {
        result,
        doubt,
        machines,
    });
}

pub(super) fn how(one: &Stands, update: &UpdateRecord) -> Outcome {
    match one.result {
        None if one.tries == 0 => Outcome::Waits,
        None => Outcome::Tested,
        Some(VersionResult::Passed) => Outcome::Passed,
        Some(VersionResult::Failed) => match one.after_failure(update) {
            AfterFailure::AnotherTry => Outcome::TestedAgain,
            AfterFailure::NoTryLeft => Outcome::Failed,
            AfterFailure::OwnerSaidNo => Outcome::LeftBehind,
        },
        Some(VersionResult::NeedsPerson) => Outcome::Differs,
        Some(VersionResult::ParentFailed) => Outcome::ParentFailed,
        Some(VersionResult::Unsure) => Outcome::Unsure,
    }
}

/// Where a machine that serves no wish belongs.
fn place<'a>(map: &mut Map<'a>, machine: &'a MachineRecord) {
    let release = match &machine.purpose {
        Purpose::App(Serves::Everyone { release }) => release,
        Purpose::App(Serves::Shared { .. } | Serves::Private { .. }) => return,
        Purpose::Database if machine.world == World::Live => {
            map.databases.push(machine);
            return;
        }
        Purpose::Database | Purpose::Workspace { .. } => {
            map.others.push(machine);
            return;
        }
    };
    let next = map.update.filter(|_| map.has_next).map(|update| &update.to);
    if next == Some(release) && map.live != Some(release) {
        map.next_main.push(machine);
    } else if machine.world == World::Live && map.live.is_none_or(|live| live == release) {
        map.main.push(machine);
    } else {
        map.others.push(machine);
    }
}

pub(super) fn is_test(machine: &MachineRecord) -> bool {
    let is_workshop = matches!(machine.purpose, Purpose::Workspace { .. });
    is_workshop || machine.world != World::Live
}

/// The one that says most about the main app: a live one before one of the tests, and an awake one first.
pub(super) fn the_main_one(machines: &[&MachineRecord]) -> Option<Kind> {
    let all = machines
        .iter()
        .filter_map(|one| Some((is_test(one), Kind::of(one.state)?)));
    all.min().map(|(_, kind)| kind)
}

fn counts(machines: &[MachineRecord]) -> Counts {
    let mut counts = Counts::default();
    for machine in machines {
        let Some(kind) = Kind::of(machine.state) else {
            continue;
        };
        match kind {
            Kind::Awake => counts.awake += 1,
            Kind::Asleep => counts.asleep += 1,
            Kind::Moving => counts.moving += 1,
            Kind::NoAnswer => counts.no_answer += 1,
        }
        counts.tests += usize::from(is_test(machine));
    }
    counts
}
