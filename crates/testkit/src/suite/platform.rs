//! The suite for `Machines`, `Points`, `Networks`, `Disks` and `Capacity`, which are five sides of
//! one platform.

use super::cases;
use crate::build::machine;
use std::sync::Arc;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{DiskId, MachineId, NetworkId, OperationId, PointId};
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Networks, Phase, PlatformError, Points, Seen, Size, Tag, Which,
};

/// What the real side tests on a running virtax.
pub const NOT_PROVEN: [&str; 7] = [
    "machines in two networks cannot reach each other, and no machine reaches the internet",
    "a fork goes on with the memory of its point",
    "nothing in a machine that stands still runs, and its connections are there when it goes on",
    "a machine that sleeps gives its memory back to the server, and has it again when it wakes",
    "how long each call takes, and that it ends at its time limit",
    "what a call does when its answer is lost, or comes after the time limit",
    "many calls at the same moment",
];

/// A platform on which nothing carries `operation` yet. Every case removes what it made, and does
/// not mind what others made.
pub struct Setup {
    pub machines: Arc<dyn Machines>,
    pub points: Arc<dyn Points>,
    pub networks: Arc<dyn Networks>,
    pub disks: Arc<dyn Disks>,
    pub capacity: Arc<dyn Capacity>,
    /// It must be new for every case, because it is what the case looks for.
    pub operation: OperationId,
    pub image: ImageRef,
    pub size: Size,
    pub foreign: Foreign,
    /// `None` on the real platform, which cannot be told to do this. The adapter has tests of its
    /// own for it.
    pub mishaps: Option<Mishaps>,
}

pub type Spoil<Id> = Box<dyn Fn(&Id) -> Result<(), PlatformError> + Send + Sync>;

/// What can go wrong on the platform itself.
pub struct Mishaps {
    /// The point stays, but no machine can start from it any more.
    pub spoil_point: Spoil<PointId>,
    /// Asked to sleep, the machine begins to fall asleep and never gets there.
    pub never_sleeps: Spoil<MachineId>,
}

/// What somebody else has on the same platform, without our mark. The setup makes it past the
/// adapter. The machine runs, and the network and the disk are the machine's.
pub struct Foreign {
    pub machine: MachineId,
    /// It is ready.
    pub point: PointId,
    pub network: NetworkId,
    pub disk: DiskId,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        what_is_made_is_found_by_its_labels
        a_fork_and_its_disk_have_labels_of_their_own
        a_disk_boots_one_machine
        a_machine_sleeps_and_wakes
        a_machine_stands_still_and_goes_on
        only_a_machine_that_runs_can_stand_still
        a_machine_leaves_its_disk_and_network
        a_point_outlives_its_machine_and_forks_outlive_the_point
        removing_what_is_gone_is_a_success
        what_does_not_exist_is_gone
        only_machines_that_are_awake_take_room
        a_machine_that_does_not_fit_is_refused
        what_is_not_ours_is_never_touched
        a_point_that_is_unusable_is_not_ready
        a_machine_that_never_falls_asleep_can_be_removed
    }
}

fn ids<Id>(seen: Vec<Seen<Id>>) -> Vec<Id> {
    seen.into_iter().map(|one| one.id).collect()
}

impl Setup {
    fn tag(&self, step: usize) -> Tag {
        Tag {
            operation: self.operation.clone(),
            step,
        }
    }

    /// A machine that runs, with the tag 1. Its network has the tag 0.
    async fn machine(&self) -> (MachineId, NetworkId) {
        let network = self.networks.create(&self.tag(0)).await.unwrap();
        let tag = self.tag(1);
        let made = self.machines.create(&self.image, self.size, &network, &tag);
        let machine = made.await.unwrap();
        self.machines.arrived(&machine).await.unwrap();
        (machine, network)
    }

    /// A point that is ready, with the tag 2.
    async fn point(&self, of: &MachineId) -> PointId {
        let point = self.points.capture(of, &self.tag(2)).await.unwrap();
        self.points.ready(&point).await.unwrap();
        point
    }

    /// A fork that runs. Its disk has the tag `step`, and the fork the one after it.
    async fn fork(&self, point: &PointId, network: &NetworkId, step: usize) -> (MachineId, DiskId) {
        let tag = self.tag(step);
        let disk = self.points.copy_boot_disk(point, &tag).await.unwrap();
        let tag = self.tag(step + 1);
        let fork = self.machines.start_from(point, &disk, network, &tag);
        let fork = fork.await.unwrap();
        self.machines.arrived(&fork).await.unwrap();
        (fork, disk)
    }

    async fn machines_of(&self, step: usize) -> Vec<MachineId> {
        let which = Which::MadeBy(self.tag(step));
        ids(self.machines.list(&which).await.unwrap())
    }

    async fn disks_of(&self, step: usize) -> Vec<DiskId> {
        let which = Which::MadeBy(self.tag(step));
        ids(self.disks.list(&which).await.unwrap())
    }

    /// Removes everything with our tags, and looks that it is gone.
    async fn clean(&self) {
        for step in 0..10 {
            for id in self.machines_of(step).await {
                self.machines.remove(&id).await.unwrap();
            }
        }
        for step in 0..10 {
            let which = Which::MadeBy(self.tag(step));
            for id in ids(self.points.list(&which).await.unwrap()) {
                self.points.remove(&id).await.unwrap();
            }
            for id in self.disks_of(step).await {
                self.disks.remove(&id).await.unwrap();
            }
            for id in ids(self.networks.list(&which).await.unwrap()) {
                self.networks.remove(&id).await.unwrap();
            }
            assert_eq!(self.machines_of(step).await, []);
            assert_eq!(self.disks_of(step).await, []);
            assert_eq!(self.points.list(&which).await, Ok(vec![]));
            assert_eq!(self.networks.list(&which).await, Ok(vec![]));
        }
    }
}

async fn what_is_made_is_found_by_its_labels(setup: Setup) {
    let (machine, network) = setup.machine().await;
    let point = setup.point(&machine).await;
    let disk = setup.disks.create(16 << 20, &setup.tag(3)).await.unwrap();
    let seen = |step| Some(setup.tag(step));

    let which = Which::MadeBy(setup.tag(1));
    let found = setup.machines.list(&which).await.unwrap();
    assert_eq!((found.len(), &found[0].id), (1, &machine));
    assert_eq!(found[0].tag, seen(1));
    assert_eq!(setup.machines_of(2).await, [], "another step");

    let all = setup.machines.list(&Which::AllOurs).await.unwrap();
    assert!(all.contains(&found[0]));
    let all = setup.points.list(&Which::AllOurs).await.unwrap();
    assert!(all.iter().any(|one| one.id == point && one.tag == seen(2)));
    let all = setup.networks.list(&Which::AllOurs).await.unwrap();
    assert!(
        all.iter()
            .any(|one| one.id == network && one.tag == seen(0))
    );
    let all = setup.disks.list(&Which::AllOurs).await.unwrap();
    assert!(all.iter().any(|one| one.id == disk && one.tag == seen(3)));
    // The disk of a machine from an image is found by the labels of the machine.
    assert_eq!(setup.disks_of(1).await.len(), 1);
    setup.clean().await;
}

/// The platform gives a copy the labels of its source, unless it gets a complete set.
async fn a_fork_and_its_disk_have_labels_of_their_own(setup: Setup) {
    let (machine, network) = setup.machine().await;
    let point = setup.point(&machine).await;
    let (fork, disk) = setup.fork(&point, &network, 3).await;
    assert_eq!(setup.machines_of(1).await, [machine]);
    assert_eq!(setup.machines_of(2).await, [], "the labels of the point");
    assert_eq!(setup.machines_of(4).await, [fork]);
    assert_eq!(setup.disks_of(2).await, [], "the labels of the point");
    assert_eq!(setup.disks_of(3).await, [disk]);
    setup.clean().await;
}

async fn a_disk_boots_one_machine(setup: Setup) {
    let (machine, network) = setup.machine().await;
    let point = setup.point(&machine).await;
    let (_, disk) = setup.fork(&point, &network, 3).await;
    // The step 4 is the one that made the first machine.
    for (step, machines) in [(4, 1), (5, 0)] {
        let tag = setup.tag(step);
        let again = setup.machines.start_from(&point, &disk, &network, &tag);
        again.await.unwrap_err();
        assert_eq!(setup.machines_of(step).await.len(), machines);
    }
    setup.clean().await;
}

async fn a_machine_sleeps_and_wakes(setup: Setup) {
    let (machine, _) = setup.machine().await;
    let phase = async || setup.machines.phase(&machine).await.unwrap();
    assert_eq!(phase().await, Phase::Running);
    setup.machines.sleep(&machine).await.unwrap();
    assert_eq!(phase().await, Phase::Asleep);
    setup.machines.wake(&machine).await.unwrap();
    assert_eq!(phase().await, Phase::Running);
    // One that sleeps can be removed too.
    setup.machines.sleep(&machine).await.unwrap();
    setup.clean().await;
}

/// Its point is as good as any other: a machine that starts from it runs, whatever the first one does.
async fn a_machine_stands_still_and_goes_on(setup: Setup) {
    let (machine, network) = setup.machine().await;
    let machines = &setup.machines;
    let declared = async || setup.capacity.room().await.unwrap().declared_bytes;
    let before = declared().await;
    // It is asked again when an answer got lost.
    for _ in 0..2 {
        machines.pause(&machine).await.unwrap();
    }
    let phase = machines.phase(&machine).await;
    assert!(
        matches!(phase, Err(PlatformError::NotNow { .. })),
        "{phase:?}"
    );
    assert_eq!(declared().await, before, "it still has its memory");
    let point = setup.point(&machine).await;
    let phase = machines.phase(&machine).await;
    assert!(phase.is_err(), "the point has woken it: {phase:?}");
    let (fork, _) = setup.fork(&point, &network, 3).await;
    assert_eq!(machines.phase(&fork).await, Ok(Phase::Running));
    for _ in 0..2 {
        machines.resume(&machine).await.unwrap();
        assert_eq!(machines.phase(&machine).await, Ok(Phase::Running));
    }
    // One that stands still can be removed too.
    machines.pause(&machine).await.unwrap();
    setup.clean().await;
}

async fn only_a_machine_that_runs_can_stand_still(setup: Setup) {
    let (machine, _) = setup.machine().await;
    let machines = &setup.machines;
    machines.sleep(&machine).await.unwrap();
    let still = machines.pause(&machine).await;
    assert!(
        matches!(still, Err(PlatformError::NotNow { .. })),
        "{still:?}"
    );
    let woken = machines.resume(&machine).await;
    assert!(
        matches!(woken, Err(PlatformError::NotNow { .. })),
        "{woken:?}"
    );
    assert_eq!(machines.phase(&machine).await, Ok(Phase::Asleep));
    setup.clean().await;
}

async fn a_machine_leaves_its_disk_and_network(setup: Setup) {
    let (machine, network) = setup.machine().await;
    let disk = setup.disks_of(1).await.remove(0);
    let in_use = setup.networks.remove(&network).await;
    assert!(matches!(in_use, Err(PlatformError::NotNow { .. })));
    let in_use = setup.disks.remove(&disk).await;
    assert!(matches!(in_use, Err(PlatformError::NotNow { .. })));

    setup.machines.remove(&machine).await.unwrap();
    assert_eq!(setup.disks_of(1).await, std::slice::from_ref(&disk));
    setup.networks.remove(&network).await.unwrap();
    setup.disks.remove(&disk).await.unwrap();
    setup.clean().await;
}

async fn a_point_outlives_its_machine_and_forks_outlive_the_point(setup: Setup) {
    let (machine, network) = setup.machine().await;
    let point = setup.point(&machine).await;
    setup.machines.remove(&machine).await.unwrap();
    let (fork, _) = setup.fork(&point, &network, 3).await;
    setup.points.remove(&point).await.unwrap();
    assert_eq!(setup.machines.phase(&fork).await, Ok(Phase::Running));
    let copy = setup.points.copy_boot_disk(&point, &setup.tag(5)).await;
    assert_eq!(copy, Err(PlatformError::Gone));
    setup.clean().await;
}

async fn removing_what_is_gone_is_a_success(setup: Setup) {
    let (machine, network) = setup.machine().await;
    let point = setup.point(&machine).await;
    let disk = setup.disks_of(1).await.remove(0);
    for _ in 0..2 {
        setup.machines.remove(&machine).await.unwrap();
        setup.points.remove(&point).await.unwrap();
        setup.networks.remove(&network).await.unwrap();
        setup.disks.remove(&disk).await.unwrap();
    }
    setup.clean().await;
}

async fn what_does_not_exist_is_gone(setup: Setup) {
    let (gone, network) = setup.machine().await;
    setup.machines.remove(&gone).await.unwrap();
    for machine in [gone, machine("no-such-machine")] {
        let phase = setup.machines.phase(&machine).await;
        assert_eq!(phase, Err(PlatformError::Gone));
        let none = Err(PlatformError::Gone);
        assert_eq!(setup.machines.arrived(&machine).await, none);
        assert_eq!(setup.machines.sleep(&machine).await, none);
        assert_eq!(setup.machines.wake(&machine).await, none);
        assert_eq!(setup.machines.pause(&machine).await, none);
        assert_eq!(setup.machines.resume(&machine).await, none);
        let point = setup.points.capture(&machine, &setup.tag(2)).await;
        assert_eq!(point, Err(PlatformError::Gone));
    }
    setup.networks.remove(&network).await.unwrap();
    let tag = setup.tag(3);
    let nowhere = setup
        .machines
        .create(&setup.image, setup.size, &network, &tag);
    nowhere.await.unwrap_err();
    assert_eq!(setup.machines_of(3).await, []);
    setup.clean().await;
}

/// Others may start machines in the meantime, so this needs the platform for itself.
async fn only_machines_that_are_awake_take_room(setup: Setup) {
    let declared = async || setup.capacity.room().await.unwrap().declared_bytes;
    let before = declared().await;
    let (machine, _) = setup.machine().await;
    let with = before + setup.size.memory_bytes;
    assert_eq!(declared().await, with);
    setup.machines.sleep(&machine).await.unwrap();
    assert_eq!(declared().await, before);
    setup.machines.wake(&machine).await.unwrap();
    assert_eq!(declared().await, with);
    setup.clean().await;
    assert_eq!(declared().await, before);
}

async fn a_machine_that_does_not_fit_is_refused(setup: Setup) {
    let network = setup.networks.create(&setup.tag(0)).await.unwrap();
    let room = setup.capacity.room().await.unwrap();
    let size = Size {
        memory_bytes: room.total_bytes + (1 << 30),
        ..setup.size
    };
    assert!(!room.fits(size.memory_bytes));
    let tag = setup.tag(1);
    let made = setup.machines.create(&setup.image, size, &network, &tag);
    assert!(matches!(made.await, Err(PlatformError::Full { .. })));
    assert_eq!(setup.machines_of(1).await, []);
    setup.clean().await;
}

fn assert_refused<T: std::fmt::Debug>(answer: Result<T, PlatformError>, what: &str) {
    let is_refused = matches!(answer, Err(PlatformError::Refused { .. }));
    assert!(is_refused, "{what}: {answer:?}");
}

/// Others may start machines in the meantime, so this needs the platform for itself.
async fn what_is_not_ours_is_never_touched(setup: Setup) {
    let (ours, network) = setup.machine().await;
    let point = setup.point(&ours).await;
    let before = setup.capacity.room().await.unwrap().declared_bytes;
    let (machines, points, foreign) = (&setup.machines, &setup.points, &setup.foreign);
    let tag = setup.tag(3);

    assert_refused(machines.sleep(&foreign.machine).await, "sleep");
    assert_refused(machines.wake(&foreign.machine).await, "wake");
    assert_refused(machines.pause(&foreign.machine).await, "pause");
    assert_refused(machines.resume(&foreign.machine).await, "resume");
    assert_refused(machines.remove(&foreign.machine).await, "remove a machine");
    let capture = points.capture(&foreign.machine, &tag).await;
    assert_refused(capture, "capture");
    let copy = points.copy_boot_disk(&foreign.point, &tag).await;
    assert_refused(copy, "copy a disk");
    assert_refused(points.remove(&foreign.point).await, "remove a point");
    let removed = setup.networks.remove(&foreign.network).await;
    assert_refused(removed, "remove a network");
    let removed = setup.disks.remove(&foreign.disk).await;
    assert_refused(removed, "remove a disk");

    // Nothing of ours starts in a network or from a disk of others.
    let into = machines.create(&setup.image, setup.size, &foreign.network, &tag);
    assert_refused(into.await, "create in a network");
    let disk = points.copy_boot_disk(&point, &setup.tag(4)).await.unwrap();
    let tag = setup.tag(5);
    let into = machines.start_from(&point, &disk, &foreign.network, &tag);
    assert_refused(into.await, "fork into a network");
    let with = machines.start_from(&point, &foreign.disk, &network, &tag);
    assert_refused(with.await, "fork with a disk");

    let after = setup.capacity.room().await.unwrap().declared_bytes;
    assert_eq!(after, before, "it still runs");
    let all = Which::AllOurs;
    let seen = ids(machines.list(&all).await.unwrap());
    assert!(!seen.contains(&foreign.machine));
    let seen = ids(points.list(&all).await.unwrap());
    assert!(!seen.contains(&foreign.point));
    let seen = ids(setup.networks.list(&all).await.unwrap());
    assert!(!seen.contains(&foreign.network));
    let seen = ids(setup.disks.list(&all).await.unwrap());
    assert!(!seen.contains(&foreign.disk));
    setup.clean().await;
}

/// Otherwise a version is published, and nobody can get a fork of it.
async fn a_point_that_is_unusable_is_not_ready(setup: Setup) {
    let Some(mishaps) = &setup.mishaps else {
        eprintln!("not played: this platform cannot be told to do it");
        return;
    };
    let (machine, _) = setup.machine().await;
    let point = setup.point(&machine).await;
    (mishaps.spoil_point)(&point).unwrap();
    assert_refused(setup.points.ready(&point).await, "ready");
    let copy = setup.points.copy_boot_disk(&point, &setup.tag(3)).await;
    assert_refused(copy, "copy a disk");
    assert_eq!(setup.disks_of(3).await, []);
    setup.clean().await;
}

async fn a_machine_that_never_falls_asleep_can_be_removed(setup: Setup) {
    let Some(mishaps) = &setup.mishaps else {
        eprintln!("not played: this platform cannot be told to do it");
        return;
    };
    let (machine, _) = setup.machine().await;
    (mishaps.never_sleeps)(&machine).unwrap();
    let asleep = setup.machines.sleep(&machine).await;
    assert!(matches!(asleep, Err(PlatformError::Unknown { .. })));
    assert_eq!(setup.machines.phase(&machine).await, Ok(Phase::Moving));
    setup.machines.remove(&machine).await.unwrap();
    assert_eq!(setup.machines_of(1).await, []);
    setup.clean().await;
}
