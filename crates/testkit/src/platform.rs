//! The virtual machine platform in memory. It follows what virtax 0.1.19 does:
//! - The first free address is given out again as soon as its machine is removed. A machine that
//!   sleeps keeps its address.
//! - Creating a machine returns before it runs, and capturing one before the point can be used.
//! - A machine that sleeps gives back its memory. Waking it needs room again.
//! - A machine that stands still keeps its memory, its address and its room, and a point can be taken of it.
//! - Removing a machine leaves its disk and its network. Both refuse to go while a machine has them.
//!   A point can go at any time, and its forks stay.
//!
//! `guest.rs` holds what happens inside the machines.

use crate::fault::Faults;
use crate::guest::{Guest, GuestApp, Inside};
use crate::lock;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{DiskId, MachineId, NetworkId, OperationId, PointId};
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Networks, Phase, PlatformError, Points, Room, Seen, Size, Tag, Which,
};
use yours_core::text::Invalid;

/// What the file system needs that virtax 0.1.19 puts on every new disk.
const SMALLEST_DISK: u64 = 6_311_936;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlatformCall {
    CreateMachine,
    /// `Machines::start_from`.
    Fork,
    Phase,
    Arrived,
    Sleep,
    Wake,
    Pause,
    Resume,
    RemoveMachine,
    ListMachines,
    Capture,
    PointReady,
    CopyBootDisk,
    RemovePoint,
    ListPoints,
    CreateNetwork,
    RemoveNetwork,
    ListNetworks,
    CreateDisk,
    RemoveDisk,
    ListDisks,
    Room,
    WhoIs,
    /// All of `Workspace`.
    Files,
    Command,
    /// `Dialer::send`.
    Send,
}

/// A call that goes wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformFault {
    Refused,
    NotNow,
    Full,
    /// No answer, and it did not happen.
    Lost,
    /// No answer, and it happened.
    LostButDone,
}

/// Something is made, but not as it was asked for. For calls that create something, and `Late` for a pause too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strange {
    /// No answer. It counts for the room at once, but nobody sees it before
    /// `FakePlatform::late_things_appear`. A pause can be late too: the machine runs until then.
    Late,
    /// It exists twice, with the same labels, if there is room for both. The answer names the first
    /// one. Two forks have a disk each.
    Twice,
    /// A fork or a copy has the labels of what it was made from. Anything else has our mark, and
    /// nothing else that can be read.
    WrongLabels,
}

/// How much fits. All numbers can be changed later with `FakePlatform::set_server`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Server {
    pub total_bytes: u64,
    /// What the system itself uses.
    pub system_bytes: u64,
    /// The overcommit ratio: 100 is 1.0.
    pub ratio_percent: u32,
    /// How much of its declared size a machine really uses. Forks share memory, so it can be less
    /// than 100.
    pub used_percent: u32,
}

impl Default for Server {
    /// 8 GiB, of which the system uses 512 MiB: 15 machines of 512 MiB.
    fn default() -> Self {
        Self {
            total_bytes: 8 << 30,
            system_bytes: 512 << 20,
            ratio_percent: 100,
            used_percent: 100,
        }
    }
}

#[derive(Debug, Clone)]
struct Labels {
    ours: bool,
    tag: Option<Tag>,
}

struct Row<T> {
    labels: Labels,
    /// On its way. Nobody sees it yet.
    late: bool,
    value: T,
}

struct Table<Id, T>(BTreeMap<Id, Row<T>>);

impl<Id, T> Default for Table<Id, T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

/// All calls of the ports go through `row` and `get_mut`, so what is not ours is refused in one place.
impl<Id: Ord + Clone, T> Table<Id, T> {
    /// Also what is not ours. For what only a test can do.
    fn any(&self, id: &Id) -> Result<&T, PlatformError> {
        let row = self.0.get(id).filter(|row| !row.late);
        row.map(|row| &row.value).ok_or(PlatformError::Gone)
    }

    fn row(&self, id: &Id) -> Result<&Row<T>, PlatformError> {
        let row = self.0.get(id).filter(|row| !row.late);
        let row = row.ok_or(PlatformError::Gone)?;
        if row.labels.ours {
            Ok(row)
        } else {
            Err(not_ours())
        }
    }

    fn get(&self, id: &Id) -> Result<&T, PlatformError> {
        self.row(id).map(|row| &row.value)
    }

    fn get_mut(&mut self, id: &Id) -> Result<&mut T, PlatformError> {
        self.row(id)?;
        let row = self.0.get_mut(id);
        row.map(|row| &mut row.value).ok_or(PlatformError::Gone)
    }

    fn list(&self, which: &Which) -> Vec<Seen<Id>> {
        let rows = self.0.iter();
        rows.filter(|(_, row)| row.labels.ours && !row.late)
            .filter(|(_, row)| match which {
                Which::AllOurs => true,
                Which::MadeBy(tag) => row.labels.tag.as_ref() == Some(tag),
            })
            .map(|(id, row)| Seen {
                id: id.clone(),
                tag: row.labels.tag.clone(),
            })
            .collect()
    }

    /// Late ones too: they are being made.
    fn all(&self) -> impl Iterator<Item = &T> {
        self.0.values().map(|row| &row.value)
    }
}

struct Machine {
    phase: Phase,
    /// It is `Running` for the room and its address, but nothing in it runs.
    still: bool,
    size: Size,
    disk: DiskId,
    network: NetworkId,
    guest: Guest,
}

struct Point {
    ready: bool,
    of: MachineId,
    /// The machine stood still when the point was asked for, and when it was ready.
    of_one_moment: bool,
    size: Size,
    guest: Guest,
}

impl Machine {
    /// Nothing can be said about one that stands still, and it doesn't get anywhere.
    fn goes(&self) -> Result<(), PlatformError> {
        if self.still {
            Err(not_now("the machine stands still"))
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
struct Disk {
    /// The point that it is a copy of.
    boots: Option<PointId>,
}

#[derive(Default)]
struct State {
    server: Server,
    made: u32,
    images: BTreeMap<String, Guest>,
    machines: Table<MachineId, Machine>,
    points: Table<PointId, Point>,
    networks: Table<NetworkId, ()>,
    disks: Table<DiskId, Disk>,
    /// They are there, but no machine can start from them.
    spoiled: BTreeSet<PointId>,
    never_sleep: BTreeSet<MachineId>,
    late_pauses: BTreeSet<MachineId>,
}

/// The fake of all ports in `core::ports::platform`, and of `Workspace`, `Dialer` and `Identity`.
#[derive(Default)]
pub struct FakePlatform {
    state: Mutex<State>,
    pub faults: Faults<PlatformCall, PlatformFault>,
    pub strange: Faults<PlatformCall, Strange>,
}

fn refused(why: &str) -> PlatformError {
    PlatformError::Refused {
        why: why.to_owned(),
    }
}

fn not_now(why: &str) -> PlatformError {
    PlatformError::NotNow {
        why: why.to_owned(),
    }
}

fn not_ours() -> PlatformError {
    refused("it does not have our mark")
}

fn no_answer() -> PlatformError {
    PlatformError::Unknown {
        why: "a planned lost answer".to_owned(),
    }
}

fn too_late() -> PlatformError {
    PlatformError::Unknown {
        why: "the machine is still on its way".to_owned(),
    }
}

fn is_awake(phase: Phase) -> bool {
    match phase {
        Phase::Moving | Phase::Running => true,
        Phase::Asleep | Phase::Stopped | Phase::Failed => false,
    }
}

/// A removal of something that is gone is a success.
fn or_gone(answer: Result<(), PlatformError>) -> Result<(), PlatformError> {
    match answer {
        Err(PlatformError::Gone) => Ok(()),
        other => other,
    }
}

impl State {
    /// A new ID. They sort in the order in which things were made.
    fn id<Id>(
        &mut self,
        kind: &str,
        new: impl Fn(String) -> Result<Id, Invalid>,
    ) -> Result<Id, PlatformError> {
        self.made += 1;
        new(format!("{kind}-{:04}", self.made)).map_err(|error| refused(&error.to_string()))
    }

    fn room(&self) -> Room {
        let awake = self.machines.all().filter(|one| is_awake(one.phase));
        let declared_bytes: u64 = awake.map(|one| one.size.memory_bytes).sum();
        // To the byte, so that a test can ask for just enough room.
        let used = u128::from(declared_bytes) * u128::from(self.server.used_percent) / 100;
        let used = u64::try_from(used).unwrap_or(u64::MAX);
        let used = used.saturating_add(self.server.system_bytes);
        Room {
            total_bytes: self.server.total_bytes,
            free_bytes: self.server.total_bytes.saturating_sub(used),
            declared_bytes,
            ratio_percent: self.server.ratio_percent,
        }
    }

    fn needs_room(&self, size: Size) -> Result<(), PlatformError> {
        if self.room().fits(size.memory_bytes) {
            Ok(())
        } else {
            Err(PlatformError::Full {
                why: "no worker has room for the machine".to_owned(),
            })
        }
    }

    fn first_free_address(&self) -> IpAddr {
        let first = u32::from(Ipv4Addr::new(10, 64, 0, 2));
        let is_free = |address: &IpAddr| self.machines.all().all(|m| m.guest.address != *address);
        let mut addresses = (first..).map(|number| IpAddr::V4(Ipv4Addr::from(number)));
        // There are more addresses than machines, so there is always a free one.
        addresses
            .find(is_free)
            .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
    }

    fn add_machine(
        &mut self,
        labels: Labels,
        late: bool,
        mut machine: Machine,
    ) -> Result<MachineId, PlatformError> {
        let id = self.id("machine", MachineId::new)?;
        machine.guest = machine.guest.copy(self.first_free_address());
        let row = Row {
            labels,
            late,
            value: machine,
        };
        self.machines.0.insert(id.clone(), row);
        Ok(id)
    }

    fn add_disk(
        &mut self,
        labels: Labels,
        late: bool,
        disk: Disk,
    ) -> Result<DiskId, PlatformError> {
        let id = self.id("disk", DiskId::new)?;
        let row = Row {
            labels,
            late,
            value: disk,
        };
        self.disks.0.insert(id.clone(), row);
        Ok(id)
    }

    /// Past all rules, also for a machine that is not ours.
    fn set_phase(&mut self, id: &MachineId, phase: Phase) -> Result<(), PlatformError> {
        let row = self.machines.0.get_mut(id).ok_or(PlatformError::Gone)?;
        row.value.phase = phase;
        Ok(())
    }

    /// A point that a machine can start from.
    fn usable(&self, id: &PointId) -> Result<&Point, PlatformError> {
        let point = self.points.get(id)?;
        if self.spoiled.contains(id) {
            return Err(refused("the point is unusable"));
        }
        if !point.ready {
            return Err(not_now("the point is still being made"));
        }
        Ok(point)
    }

    /// Waits for a machine that is on its way.
    fn settle(&mut self, id: &MachineId) -> Result<Phase, PlatformError> {
        let stays = self.never_sleep.contains(id);
        let machine = self.machines.get_mut(id)?;
        if machine.phase == Phase::Moving && !stays {
            machine.phase = Phase::Running;
        }
        Ok(machine.phase)
    }

    fn uses(&self, has: impl Fn(&Machine) -> bool) -> Result<(), PlatformError> {
        if self.machines.all().any(has) {
            Err(not_now("a machine still has it"))
        } else {
            Ok(())
        }
    }
}

/// What a fake and its tests need, and no port offers.
impl FakePlatform {
    pub fn new(server: Server) -> Self {
        let fake = Self::default();
        fake.set_server(server);
        fake
    }

    pub fn set_server(&self, server: Server) {
        lock(&self.state).server = server;
    }

    /// Machines that are created from this image start with these files, and this app answers.
    pub fn add_image(&self, image: &ImageRef, app: Arc<dyn GuestApp>, inside: Inside) {
        let guest = Guest::new(app, inside);
        let mut state = lock(&self.state);
        state.images.insert(image.as_str().to_owned(), guest);
    }

    /// What was on its way is there now.
    pub fn late_things_appear(&self) {
        let mut guard = lock(&self.state);
        let state = &mut *guard;
        state.machines.0.values_mut().for_each(|r| r.late = false);
        state.points.0.values_mut().for_each(|r| r.late = false);
        state.networks.0.values_mut().for_each(|r| r.late = false);
        state.disks.0.values_mut().for_each(|r| r.late = false);
        for machine in std::mem::take(&mut state.late_pauses) {
            if let Some(row) = state.machines.0.get_mut(&machine) {
                row.value.still = row.value.phase == Phase::Running;
            }
        }
    }

    /// Somebody else's machine, which runs, without our mark. No list shows it, but it takes room, an address,
    /// a network and a disk. Every call that names it is refused.
    pub fn add_foreign_machine(
        &self,
        image: &ImageRef,
        size: Size,
    ) -> Result<MachineId, PlatformError> {
        let mut state = lock(&self.state);
        let labels = Labels {
            ours: false,
            tag: None,
        };
        let network = state.id("network", NetworkId::new)?;
        let row = Row {
            labels: labels.clone(),
            late: false,
            value: (),
        };
        state.networks.0.insert(network.clone(), row);
        let id = create_machine(&mut state, image, size, &network, labels, false)?;
        state.set_phase(&id, Phase::Running)?;
        Ok(id)
    }

    /// A point of somebody else's machine, ready and without our mark.
    pub fn add_foreign_point(&self, machine: &MachineId) -> Result<PointId, PlatformError> {
        let mut state = lock(&self.state);
        let from = state.machines.any(machine)?;
        let point = Point {
            ready: true,
            of: machine.clone(),
            of_one_moment: false,
            size: from.size,
            guest: from.guest.copy(from.guest.address),
        };
        let id = state.id("point", PointId::new)?;
        let labels = Labels {
            ours: false,
            tag: None,
        };
        let row = Row {
            labels,
            late: false,
            value: point,
        };
        state.points.0.insert(id.clone(), row);
        Ok(id)
    }

    /// The machine breaks down.
    pub fn break_machine(&self, machine: &MachineId) -> Result<(), PlatformError> {
        lock(&self.state).set_phase(machine, Phase::Failed)
    }

    /// The point stays, but no machine can start from it any more.
    pub fn spoil_point(&self, point: &PointId) -> Result<(), PlatformError> {
        let mut state = lock(&self.state);
        state.points.any(point)?;
        state.spoiled.insert(point.clone());
        Ok(())
    }

    /// Asked to sleep, the machine begins to fall asleep and never gets there.
    pub fn never_sleeps(&self, machine: &MachineId) -> Result<(), PlatformError> {
        let mut state = lock(&self.state);
        state.machines.any(machine)?;
        state.never_sleep.insert(machine.clone());
        Ok(())
    }

    pub fn stands_still(&self, machine: &MachineId) -> Result<bool, PlatformError> {
        Ok(lock(&self.state).machines.any(machine)?.still)
    }

    /// Whether the machine stood still from the call that took the point until the point was ready. If not, the
    /// disk in a point of virtax 0.1.19 can be older than its memory, and nothing in the point says so.
    pub fn is_of_one_moment(&self, point: &PointId) -> Result<bool, PlatformError> {
        Ok(lock(&self.state).points.any(point)?.of_one_moment)
    }

    pub fn address(&self, machine: &MachineId) -> Result<IpAddr, PlatformError> {
        Ok(lock(&self.state).machines.any(machine)?.guest.address)
    }

    pub fn network(&self, machine: &MachineId) -> Result<NetworkId, PlatformError> {
        Ok(lock(&self.state).machines.any(machine)?.network.clone())
    }

    pub fn disk(&self, machine: &MachineId) -> Result<DiskId, PlatformError> {
        Ok(lock(&self.state).machines.any(machine)?.disk.clone())
    }

    /// The IDs of all that exists, also of what is late and of what is not ours. For tests that say
    /// "nothing is left behind".
    pub fn everything(&self) -> Vec<String> {
        let state = lock(&self.state);
        let machines = state.machines.0.keys().map(ToString::to_string);
        let points = state.points.0.keys().map(ToString::to_string);
        let networks = state.networks.0.keys().map(ToString::to_string);
        let disks = state.disks.0.keys().map(ToString::to_string);
        machines
            .chain(points)
            .chain(networks)
            .chain(disks)
            .collect()
    }

    /// Everything that this operation made is gone at once, except its points.
    pub(crate) fn discard(&self, operation: &OperationId) {
        fn drop_all<Id: Ord, T>(table: &mut Table<Id, T>, operation: &OperationId) {
            table.0.retain(|_, row| {
                let tag = row.labels.tag.as_ref();
                tag.is_none_or(|tag| tag.operation != *operation)
            });
        }
        let mut state = lock(&self.state);
        drop_all(&mut state.machines, operation);
        drop_all(&mut state.disks, operation);
        drop_all(&mut state.networks, operation);
    }

    /// The inside of a machine that runs.
    pub(crate) fn running(&self, machine: &MachineId) -> Result<Guest, PlatformError> {
        let state = lock(&self.state);
        let machine = state.machines.get(machine)?;
        if machine.phase == Phase::Running && !machine.still {
            Ok(machine.guest.clone())
        } else {
            Err(not_now("the machine does not run"))
        }
    }

    /// The machine that is awake with this address. virtax does not name one that sleeps.
    pub(crate) fn at_address(&self, address: IpAddr) -> Option<MachineId> {
        let state = lock(&self.state);
        let mut rows = state.machines.0.iter().filter(|(_, row)| !row.late);
        let found =
            rows.find(|(_, row)| is_awake(row.value.phase) && row.value.guest.address == address);
        found.map(|(id, _)| id.clone())
    }

    /// One call, with the failure that a test planned for it.
    pub(crate) fn planned<T>(
        &self,
        call: PlatformCall,
        act: impl FnOnce() -> Result<T, PlatformError>,
    ) -> Result<T, PlatformError> {
        let why = "a planned failure";
        match self.faults.take(&call) {
            None => act(),
            Some(PlatformFault::Refused) => Err(refused(why)),
            Some(PlatformFault::NotNow) => Err(not_now(why)),
            Some(PlatformFault::Full) => Err(PlatformError::Full {
                why: why.to_owned(),
            }),
            Some(PlatformFault::Lost) => Err(no_answer()),
            Some(PlatformFault::LostButDone) => {
                act()?;
                Err(no_answer())
            }
        }
    }

    fn call<T>(
        &self,
        call: PlatformCall,
        act: impl FnOnce(&mut State) -> Result<T, PlatformError>,
    ) -> Result<T, PlatformError> {
        self.planned(call, || act(&mut lock(&self.state)))
    }

    /// A call that creates something. `old` are the labels of what it is made from.
    fn create<Id>(
        &self,
        call: PlatformCall,
        tag: &Tag,
        old: impl FnOnce(&State) -> Option<Labels>,
        one: impl Fn(&mut State, Labels, bool) -> Result<Id, PlatformError>,
    ) -> Result<Id, PlatformError> {
        let strange = self.strange.take(&call);
        let right = Labels {
            ours: true,
            tag: Some(tag.clone()),
        };
        self.call(call, |state| match strange {
            None => one(state, right, false),
            Some(Strange::Late) => {
                one(state, right, true)?;
                Err(no_answer())
            }
            Some(Strange::Twice) => {
                let first = one(state, right.clone(), false)?;
                // It may fail, for example without room for two. Its error would say that nothing
                // happened, and the first one is there.
                let _ = one(state, right, false);
                Ok(first)
            }
            Some(Strange::WrongLabels) => {
                let unreadable = Labels {
                    ours: true,
                    tag: None,
                };
                let labels = old(state).unwrap_or(unreadable);
                one(state, labels, false)
            }
        })
    }
}

fn create_machine(
    state: &mut State,
    image: &ImageRef,
    size: Size,
    network: &NetworkId,
    labels: Labels,
    late: bool,
) -> Result<MachineId, PlatformError> {
    let guest = state.images.get(image.as_str()).cloned();
    let guest = guest.ok_or_else(|| refused("no such image"))?;
    state.needs_room(size)?;
    let machine = Machine {
        phase: Phase::Moving,
        still: false,
        size,
        disk: state.add_disk(labels.clone(), late, Disk::default())?,
        network: network.clone(),
        guest,
    };
    state.add_machine(labels, late, machine)
}

impl Machines for FakePlatform {
    fn create<'a>(
        &'a self,
        image: &'a ImageRef,
        size: Size,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Box::pin(async move {
            let one = |state: &mut State, labels: Labels, late: bool| {
                state.networks.get(network)?;
                create_machine(state, image, size, network, labels, late)
            };
            FakePlatform::create(self, PlatformCall::CreateMachine, tag, |_| None, one)
        })
    }

    fn start_from<'a>(
        &'a self,
        point: &'a PointId,
        boot: &'a DiskId,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Box::pin(async move {
            // The second machine of `Strange::Twice` has a disk of its own: a disk boots one machine.
            let is_second = Cell::new(false);
            let one = |state: &mut State, labels: Labels, late: bool| {
                let from = state.usable(point)?;
                let (size, guest) = (from.size, from.guest.clone());
                if state.disks.get(boot)?.boots.as_ref() != Some(point) {
                    return Err(refused("the disk is not a copy of the point's boot disk"));
                }
                if !is_second.get() {
                    state.uses(|machine| machine.disk == *boot)?;
                }
                state.networks.get(network)?;
                state.needs_room(size)?;
                let disk = if is_second.replace(true) {
                    let boots = Some(point.clone());
                    state.add_disk(labels.clone(), late, Disk { boots })?
                } else {
                    boot.clone()
                };
                let machine = Machine {
                    phase: Phase::Moving,
                    still: false,
                    size,
                    disk,
                    network: network.clone(),
                    guest,
                };
                state.add_machine(labels, late, machine)
            };
            let old = |state: &State| Some(state.points.row(point).ok()?.labels.clone());
            FakePlatform::create(self, PlatformCall::Fork, tag, old, one)
        })
    }

    /// A new machine is `Moving` for the first who asks, and runs after that.
    fn phase<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, Phase, PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::Phase, |state| {
                state.machines.get(machine)?.goes()?;
                let phase = state.machines.get(machine)?.phase;
                state.settle(machine)?;
                Ok(phase)
            })
        })
    }

    fn arrived<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::Arrived, |state| {
                state.machines.get(machine)?.goes()?;
                match state.settle(machine)? {
                    Phase::Running => Ok(()),
                    Phase::Moving => Err(too_late()),
                    Phase::Failed => Err(refused("the machine failed")),
                    Phase::Asleep | Phase::Stopped => Err(not_now("the machine is not starting")),
                }
            })
        })
    }

    fn sleep<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::Sleep, |state| {
                let stays = state.never_sleep.contains(machine);
                let machine = state.machines.get_mut(machine)?;
                match machine.phase {
                    Phase::Running | Phase::Moving if stays => {
                        machine.phase = Phase::Moving;
                        return Err(too_late());
                    }
                    Phase::Running | Phase::Asleep => {
                        machine.phase = Phase::Asleep;
                        machine.still = false;
                    }
                    Phase::Moving | Phase::Stopped | Phase::Failed => {
                        return Err(not_now("the machine does not run"));
                    }
                }
                Ok(())
            })
        })
    }

    fn wake<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::Wake, |state| {
                state.machines.get(machine)?.goes()?;
                let Machine { phase, size, .. } = state.machines.get(machine)?;
                match phase {
                    Phase::Running => return Ok(()),
                    Phase::Asleep => state.needs_room(*size)?,
                    Phase::Moving | Phase::Stopped | Phase::Failed => {
                        return Err(not_now("the machine does not sleep"));
                    }
                }
                state.machines.get_mut(machine)?.phase = Phase::Running;
                Ok(())
            })
        })
    }

    fn pause<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            let is_late = self.strange.take(&PlatformCall::Pause).is_some();
            self.call(PlatformCall::Pause, |state| {
                let row = state.machines.get_mut(machine)?;
                if row.phase != Phase::Running {
                    return Err(not_now("the machine does not run"));
                }
                if is_late {
                    state.late_pauses.insert(machine.clone());
                    return Err(no_answer());
                }
                row.still = true;
                Ok(())
            })
        })
    }

    fn resume<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::Resume, |state| {
                let row = state.machines.get_mut(machine)?;
                match row.phase {
                    Phase::Running => row.still = false,
                    // The server went down while the machine stood still.
                    Phase::Stopped => row.phase = Phase::Running,
                    Phase::Moving | Phase::Asleep | Phase::Failed => {
                        return Err(not_now("the machine does not stand still"));
                    }
                }
                Ok(())
            })
        })
    }

    fn remove<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            or_gone(self.call(PlatformCall::RemoveMachine, |state| {
                state.machines.get(machine)?;
                state.machines.0.remove(machine);
                Ok(())
            }))
        })
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<MachineId>>, PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::ListMachines, |state| {
                Ok(state.machines.list(which))
            })
        })
    }
}

impl Points for FakePlatform {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        Box::pin(async move {
            let one = |state: &mut State, labels: Labels, late: bool| {
                let from = state.machines.get(machine)?;
                if from.phase != Phase::Running {
                    return Err(not_now("the machine does not run"));
                }
                let point = Point {
                    ready: false,
                    of: machine.clone(),
                    of_one_moment: from.still,
                    size: from.size,
                    guest: from.guest.copy(from.guest.address),
                };
                let id = state.id("point", PointId::new)?;
                let row = Row {
                    labels,
                    late,
                    value: point,
                };
                state.points.0.insert(id.clone(), row);
                Ok(id)
            };
            FakePlatform::create(self, PlatformCall::Capture, tag, |_| None, one)
        })
    }

    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::PointReady, |state| {
                let of = state.points.get(point)?.of.clone();
                let is_still = state.machines.any(&of).is_ok_and(|of| of.still);
                let one = state.points.get_mut(point)?;
                if !one.ready {
                    one.of_one_moment &= is_still;
                }
                one.ready = true;
                state.usable(point).map(|_| ())
            })
        })
    }

    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, DiskId, PlatformError> {
        Box::pin(async move {
            let one = |state: &mut State, labels: Labels, late: bool| {
                state.usable(point)?;
                let boots = Some(point.clone());
                state.add_disk(labels, late, Disk { boots })
            };
            let old = |state: &State| Some(state.points.row(point).ok()?.labels.clone());
            FakePlatform::create(self, PlatformCall::CopyBootDisk, tag, old, one)
        })
    }

    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            or_gone(self.call(PlatformCall::RemovePoint, |state| {
                state.points.get(point)?;
                state.points.0.remove(point);
                Ok(())
            }))
        })
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::ListPoints, |state| {
                Ok(state.points.list(which))
            })
        })
    }
}

impl Networks for FakePlatform {
    fn create<'a>(&'a self, tag: &'a Tag) -> Answer<'a, NetworkId, PlatformError> {
        Box::pin(async move {
            let one = |state: &mut State, labels: Labels, late: bool| {
                let id = state.id("network", NetworkId::new)?;
                let row = Row {
                    labels,
                    late,
                    value: (),
                };
                state.networks.0.insert(id.clone(), row);
                Ok(id)
            };
            FakePlatform::create(self, PlatformCall::CreateNetwork, tag, |_| None, one)
        })
    }

    fn remove<'a>(&'a self, network: &'a NetworkId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            or_gone(self.call(PlatformCall::RemoveNetwork, |state| {
                state.networks.get(network)?;
                state.uses(|machine| machine.network == *network)?;
                state.networks.0.remove(network);
                Ok(())
            }))
        })
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<NetworkId>>, PlatformError> {
        Box::pin(async move {
            self.call(PlatformCall::ListNetworks, |state| {
                Ok(state.networks.list(which))
            })
        })
    }
}

impl Disks for FakePlatform {
    /// The fake does not count bytes on disks.
    fn create<'a>(&'a self, bytes: u64, tag: &'a Tag) -> Answer<'a, DiskId, PlatformError> {
        Box::pin(async move {
            let one = |state: &mut State, labels: Labels, late: bool| {
                if bytes < SMALLEST_DISK {
                    return Err(refused("the disk is too small for its file system"));
                }
                state.add_disk(labels, late, Disk::default())
            };
            FakePlatform::create(self, PlatformCall::CreateDisk, tag, |_| None, one)
        })
    }

    fn remove<'a>(&'a self, disk: &'a DiskId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            or_gone(self.call(PlatformCall::RemoveDisk, |state| {
                state.disks.get(disk)?;
                state.uses(|machine| machine.disk == *disk)?;
                state.disks.0.remove(disk);
                Ok(())
            }))
        })
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<DiskId>>, PlatformError> {
        Box::pin(
            async move { self.call(PlatformCall::ListDisks, |state| Ok(state.disks.list(which))) },
        )
    }
}

impl Capacity for FakePlatform {
    fn room(&self) -> Answer<'_, Room, PlatformError> {
        Box::pin(async move { self.call(PlatformCall::Room, |state| Ok(state.room())) })
    }
}
