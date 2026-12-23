//! The suite for `Fleet`. `crates/fleet` runs it on the fake platform, and later on virtax.

use super::cases;
use super::guest::{get, shows};
use crate::build::{epoch, main_app, person, point, release, version};
use crate::fleet::private;
use crate::ledger::{FakeLedger, LedgerCall, LedgerFault};
use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::AppSource;
use yours_core::ids::{MachineId, PointId, TestWorldId};
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, NewBuild, Retire, WorldCopy};
use yours_core::ports::guest::{DialError, Dialer, Limits, Page, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::PlatformError;
use yours_core::serves::{Serves, World};

/// What `crates/fleet` tests by itself, on the fake platform and on virtax.
pub const NOT_PROVEN: [&str; 7] = [
    "a crash after any step leaves nothing behind after a restart",
    "a machine with an open lease never sleeps and is not removed before the time limit",
    "many calls at the same moment start or wake one machine once",
    "many calls at the same moment do not go over the room",
    "a machine that appears late, or twice, is found and removed",
    "a fork has a network of its own, and no way to the internet",
    "a sleeping machine is woken, and sleeps when it is idle",
];

/// A fleet without machines, versions and worlds.
pub struct Setup {
    pub fleet: Arc<dyn Fleet>,
    pub dialer: Arc<dyn Dialer>,
    pub workspace: Arc<dyn Workspace>,
    /// The one that the fleet writes to. It is the fake one on virtax too, because it can fail.
    pub ledger: Arc<FakeLedger>,
    /// Makes a machine fail, past the fleet.
    pub break_machine: BreakMachine,
    /// The main app of `release-1`.
    pub app: AppSource,
    /// The one of `release-2`.
    pub next_app: AppSource,
    /// A text that only the first of the two shows at `/`, and one that only the other shows.
    pub fronts: [String; 2],
    /// The app shows the text of this file at `address`. The main app does not have it.
    pub file: FilePath,
    pub address: String,
    /// With this text in the file, the app does not start.
    pub broken: String,
    /// A point of a database, for test worlds.
    pub database: PointId,
}

pub type BreakMachine = Box<dyn for<'a> Fn(&'a MachineId) -> Answer<'a, (), PlatformError>>;

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        what_was_not_built_has_no_machine
        everyone_shares_the_main_app
        two_releases_stand_side_by_side
        a_retired_release_is_gone_and_its_forks_stay
        a_private_fork_is_for_one_person_version_and_epoch
        a_version_has_its_files_and_its_parent_has_not
        what_happens_in_a_fork_stays_there
        a_workspace_touches_no_version
        a_version_that_cannot_start_is_not_published
        a_test_world_has_machines_of_its_own
        machines_go_and_the_version_stays
        a_retired_version_is_gone
        a_retirement_that_failed_can_be_repeated
        a_machine_that_failed_is_replaced
    }
}

fn lease_for(name: &str, id: &str, number: u64) -> Serves {
    private(&version(id), &person(name), epoch(number))
}

fn shared(id: &str) -> Serves {
    let version = version(id);
    Serves::Shared { version }
}

impl Setup {
    fn text(&self, text: &str) -> Vec<SourceFile> {
        vec![SourceFile {
            path: self.file.clone(),
            content: text.as_bytes().to_vec(),
        }]
    }

    async fn publish(&self, id: &str, parent: &PointId, text: &str) -> Result<PointId, FleetError> {
        let build = NewBuild {
            version: version(id),
            parent: parent.clone(),
            files: self.text(text),
        };
        self.fleet.publish(&build).await
    }

    /// The main app of `release-1`.
    async fn base(&self) -> PointId {
        let first = release("release-1");
        self.fleet.build_base(&first, &self.app).await.unwrap()
    }

    /// The main app, and the version `steps` that shows this text.
    async fn with_steps(&self, text: &str) -> (PointId, PointId) {
        let base = self.base().await;
        let steps = self.publish("steps", &base, text).await;
        (base, steps.unwrap())
    }

    async fn lease(&self, serves: &Serves) -> Lease {
        self.fleet.lease(&World::Live, serves).await.unwrap()
    }

    async fn page(&self, machine: &MachineId) -> Page {
        self.try_page(machine, &self.address).await.unwrap()
    }

    /// It runs the main app of `release-1`, or of `release-2`.
    async fn assert_front(&self, machine: &MachineId, is_next: bool) {
        let page = self.try_page(machine, "/").await.unwrap();
        let [first, next] = &self.fronts;
        assert_eq!(
            (shows(&page, first), shows(&page, next)),
            (!is_next, is_next)
        );
    }

    async fn try_page(&self, machine: &MachineId, address: &str) -> Result<Page, DialError> {
        let limits = Limits {
            time: Duration::from_secs(10),
            bytes: 1 << 20,
        };
        let request = get(address);
        self.dialer.send(machine, &request, limits).await
    }

    async fn in_ledger(&self, machine: &MachineId) -> MachineRecord {
        self.ledger.machine(machine).await.unwrap().unwrap()
    }
}

async fn what_was_not_built_has_no_machine(setup: Setup) {
    let lease = async |serves: &Serves| setup.fleet.lease(&World::Live, serves).await.err();
    let not_built = Some(FleetError::NotBuilt);
    assert_eq!(lease(&main_app("release-1")).await, not_built);
    setup.base().await;
    assert_eq!(lease(&main_app("release-1")).await, None);
    assert_eq!(lease(&main_app("release-2")).await, not_built);
    assert_eq!(lease(&shared("steps")).await, not_built);
    assert_eq!(lease(&lease_for("ana", "steps", 2)).await, not_built);
    let nothing = point("no-such-point");
    let child = setup.publish("child", &nothing, "x").await;
    assert_eq!(child, Err(FleetError::NotBuilt));
    let workspace = setup.fleet.workspace(&nothing).await.err();
    assert_eq!(workspace, not_built);
}

async fn everyone_shares_the_main_app(setup: Setup) {
    setup.base().await;
    let (one, two) = (
        setup.lease(&main_app("release-1")).await,
        setup.lease(&main_app("release-1")).await,
    );
    assert_eq!(one.machine(), two.machine());
    assert_ne!(setup.page(one.machine()).await.status, 200, "no such page");
    let record = setup.in_ledger(one.machine()).await;
    assert_eq!(record.state, MachineState::Running);
    assert_eq!(record.world, World::Live);
    assert_eq!(record.purpose, Purpose::App(main_app("release-1")));

    let machine = one.machine().clone();
    one.finish();
    drop(two);
    let again = setup.lease(&main_app("release-1")).await;
    assert_eq!(*again.machine(), machine);
}

/// While an update is tested, and until the last person has left the old release.
async fn two_releases_stand_side_by_side(setup: Setup) {
    let (one, two) = (release("release-1"), release("release-2"));
    let first = setup.base().await;
    let old = setup.lease(&main_app("release-1")).await;
    let second = setup.fleet.build_base(&two, &setup.next_app).await.unwrap();
    assert_ne!(first, second);
    // Repeating it gives the same point, and a release never changes.
    assert_eq!(setup.base().await, first);
    let again = setup.fleet.build_base(&two, &setup.next_app).await;
    assert_eq!(again, Ok(second));
    let other = setup.fleet.build_base(&one, &setup.next_app).await;
    assert_eq!(other, Err(FleetError::OtherApp));

    let new = setup.lease(&main_app("release-2")).await;
    assert_ne!(old.machine(), new.machine());
    let still_old = setup.lease(&main_app("release-1")).await;
    assert_eq!(old.machine(), still_old.machine());
    setup.assert_front(old.machine(), false).await;
    setup.assert_front(new.machine(), true).await;
    for (lease, id) in [(&old, "release-1"), (&new, "release-2")] {
        let record = setup.in_ledger(lease.machine()).await;
        assert_eq!(record.state, MachineState::Running);
        assert_eq!(record.purpose, Purpose::App(main_app(id)));
    }
}

async fn a_retired_release_is_gone_and_its_forks_stay(setup: Setup) {
    let (base, _) = setup.with_steps("the steps").await;
    let next = release("release-2");
    let next = setup.fleet.build_base(&next, &setup.next_app).await;
    next.unwrap();
    let new = setup.lease(&main_app("release-2")).await;
    let steps = setup.lease(&shared("steps")).await;
    let old = setup.lease(&main_app("release-1")).await;
    let machine = old.machine().clone();
    old.finish();

    for _ in 0..2 {
        let what = Retire::Release(release("release-1"));
        setup.fleet.retire(&what).await.unwrap();
        assert_eq!(setup.in_ledger(&machine).await.state, MachineState::Gone);
    }
    let gone = Some(FleetError::NotBuilt);
    let lease = setup
        .fleet
        .lease(&World::Live, &main_app("release-1"))
        .await;
    assert_eq!(lease.err(), gone);
    assert_eq!(setup.fleet.workspace(&base).await.err(), gone);

    for lease in [&new, &steps] {
        let state = setup.in_ledger(lease.machine()).await.state;
        assert_eq!(state, MachineState::Running);
    }
    assert!(shows(&setup.page(steps.machine()).await, "the steps"));
    let ana = setup.lease(&lease_for("ana", "steps", 2)).await;
    assert!(shows(&setup.page(ana.machine()).await, "the steps"));
    setup.assert_front(new.machine(), true).await;
    // Built again, it is a new base and not the point that is gone.
    assert_ne!(setup.base().await, base);
    let again = setup.lease(&main_app("release-1")).await;
    assert_ne!(*again.machine(), machine);
    setup.assert_front(again.machine(), false).await;
}

async fn a_private_fork_is_for_one_person_version_and_epoch(setup: Setup) {
    setup.with_steps("the steps").await;
    let ana = setup.lease(&lease_for("ana", "steps", 2)).await;
    let again = setup.lease(&lease_for("ana", "steps", 2)).await;
    assert_eq!(ana.machine(), again.machine());
    let record = setup.in_ledger(ana.machine()).await;
    assert_eq!(record.purpose, Purpose::App(lease_for("ana", "steps", 2)));

    let others = [
        lease_for("bea", "steps", 2),
        lease_for("ana", "steps", 3),
        shared("steps"),
        main_app("release-1"),
    ];
    let mut machines = vec![ana.machine().clone()];
    for serves in others {
        let lease = setup.lease(&serves).await;
        let machine = lease.machine().clone();
        assert!(!machines.contains(&machine), "{serves:?}");
        machines.push(machine);
    }
}

async fn a_version_has_its_files_and_its_parent_has_not(setup: Setup) {
    let (base, steps) = setup.with_steps("the steps").await;
    let child = setup.publish("child", &steps, "the child").await;
    let points = [base, steps, child.unwrap()];
    assert!(points[0] != points[1] && points[1] != points[2] && points[0] != points[2]);

    let main = setup.lease(&main_app("release-1")).await;
    assert_ne!(setup.page(main.machine()).await.status, 200);
    let steps = setup.lease(&shared("steps")).await;
    assert!(shows(&setup.page(steps.machine()).await, "the steps"));
    let child = setup.lease(&shared("child")).await;
    assert!(shows(&setup.page(child.machine()).await, "the child"));
}

/// Neither another person's fork nor a version that is built later has any of it.
async fn what_happens_in_a_fork_stays_there(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let ana = setup.lease(&lease_for("ana", "steps", 2)).await;
    let private = setup.text("the secret of ana");
    let written = setup.workspace.write(ana.machine(), &private).await;
    written.unwrap();
    assert!(shows(&setup.page(ana.machine()).await, "the secret"));

    let bea = setup.lease(&lease_for("bea", "steps", 2)).await;
    assert!(shows(&setup.page(bea.machine()).await, "the steps"));
    let child = NewBuild {
        version: version("child"),
        parent: steps,
        files: vec![],
    };
    setup.fleet.publish(&child).await.unwrap();
    let child = setup.lease(&shared("child")).await;
    assert!(shows(&setup.page(child.machine()).await, "the steps"));
}

async fn a_workspace_touches_no_version(setup: Setup) {
    let (_, from) = setup.with_steps("the steps").await;
    let workspace = setup.fleet.workspace(&from).await.unwrap();
    let machine = workspace.machine().clone();
    assert!(shows(&setup.page(&machine).await, "the steps"));
    let record = setup.in_ledger(&machine).await;

    assert_eq!(record.purpose, Purpose::Workspace { from });
    assert_ne!(record.world, World::Live, "it reaches test data only");

    let change = setup.text("a try");
    setup.workspace.write(&machine, &change).await.unwrap();
    assert!(shows(&setup.page(&machine).await, "a try"));
    let steps = setup.lease(&shared("steps")).await;
    assert_ne!(*steps.machine(), machine);
    assert!(shows(&setup.page(steps.machine()).await, "the steps"));
}

async fn a_version_that_cannot_start_is_not_published(setup: Setup) {
    let base = setup.base().await;
    let broken = setup.broken.clone();
    let built = setup.publish("steps", &base, &broken).await;
    assert!(matches!(built, Err(FleetError::CannotStart { .. })));
    let lease = setup.fleet.lease(&World::Live, &shared("steps")).await;
    assert_eq!(lease.err(), Some(FleetError::NotBuilt));
}

async fn a_test_world_has_machines_of_its_own(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let copy = WorldCopy {
        made_for: MadeFor::Check(version("steps")),
        app: steps,
        serves: shared("steps"),
        database: setup.database.clone(),
    };
    let one = setup.fleet.copy_world(&copy).await.unwrap();
    let two = setup.fleet.copy_world(&copy).await.unwrap();
    let live = setup.lease(&shared("steps")).await;
    let mut all = vec![&one.app, &one.database, &two.app, &two.database];
    all.push(live.machine());
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 5);
    assert_ne!(one.id, two.id);

    assert!(shows(&setup.page(&one.app).await, "the steps"));
    let world = World::Test(one.id.clone());
    let record = setup.in_ledger(&one.app).await;
    assert_eq!(record.world, world);
    assert_eq!(record.purpose, Purpose::App(shared("steps")));
    let record = setup.in_ledger(&one.database).await;
    assert_eq!(
        (record.world, record.purpose),
        (world.clone(), Purpose::Database)
    );
    let lease = setup.fleet.lease(&world, &shared("steps")).await;
    assert_eq!(*lease.unwrap().machine(), one.app);
    for other in [shared("other"), main_app("release-1")] {
        let lease = setup.fleet.lease(&world, &other).await;
        assert_eq!(lease.err(), Some(FleetError::NotBuilt));
    }

    for _ in 0..2 {
        let what = Retire::World(one.id.clone());
        setup.fleet.retire(&what).await.unwrap();
        for machine in [&one.app, &one.database] {
            let state = setup.in_ledger(machine).await.state;
            assert_eq!(state, MachineState::Gone);
        }
    }
    setup
        .fleet
        .lease(&world, &shared("steps"))
        .await
        .unwrap_err();
    assert!(shows(&setup.page(&two.app).await, "the steps"));
    let unknown = Retire::World(TestWorldId::new("no-such-world").unwrap());
    setup.fleet.retire(&unknown).await.unwrap();
}

async fn machines_go_and_the_version_stays(setup: Setup) {
    setup.with_steps("the steps").await;
    let ana = lease_for("ana", "steps", 2);
    let old = setup.lease(&ana).await;
    let machine = old.machine().clone();
    old.finish();
    let main = setup.lease(&main_app("release-1")).await;

    let what = Retire::Machines(version("steps"));
    setup.fleet.retire(&what).await.unwrap();
    assert_eq!(setup.in_ledger(&machine).await.state, MachineState::Gone);
    let main = setup.in_ledger(main.machine()).await;
    assert_eq!(main.state, MachineState::Running);
    let new = setup.lease(&ana).await;
    assert_ne!(*new.machine(), machine);
    assert!(shows(&setup.page(new.machine()).await, "the steps"));
}

async fn a_retired_version_is_gone(setup: Setup) {
    setup.with_steps("the steps").await;
    let old = setup.lease(&shared("steps")).await;
    let machine = old.machine().clone();
    old.finish();
    for _ in 0..2 {
        let what = Retire::Version(version("steps"));
        setup.fleet.retire(&what).await.unwrap();
    }
    assert_eq!(setup.in_ledger(&machine).await.state, MachineState::Gone);
    let lease = setup.fleet.lease(&World::Live, &shared("steps")).await;
    assert_eq!(lease.err(), Some(FleetError::NotBuilt));
}

/// Whatever the ledger does in the first try, a success means that everything is gone.
async fn a_retirement_that_failed_can_be_repeated(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    for (call, fault) in [
        (LedgerCall::Read, LedgerFault::Fails),
        (LedgerCall::Save, LedgerFault::Fails),
        (LedgerCall::Save, LedgerFault::FailsButDone),
    ] {
        setup.base().await;
        let copy = WorldCopy {
            made_for: MadeFor::Check(version("steps")),
            app: steps.clone(),
            serves: shared("steps"),
            database: setup.database.clone(),
        };
        let world = setup.fleet.copy_world(&copy).await.unwrap();
        let version_machine = setup.lease(&shared("steps")).await.machine().clone();
        let main_machine = setup.lease(&main_app("release-1")).await.machine().clone();
        for (what, machines) in [
            (Retire::World(world.id), vec![world.app, world.database]),
            (Retire::Machines(version("steps")), vec![version_machine]),
            (Retire::Release(release("release-1")), vec![main_machine]),
        ] {
            setup.ledger.faults.next(call, fault);
            // A fleet that finds out by itself what happened may succeed at once.
            if setup.fleet.retire(&what).await.is_err() {
                setup.fleet.retire(&what).await.unwrap();
            }
            for machine in machines {
                let state = setup.in_ledger(&machine).await.state;
                assert_eq!(state, MachineState::Gone, "{what:?} {fault:?}");
                let page = setup.try_page(&machine, "/").await;
                assert!(matches!(page, Err(DialError::NotReached { .. })));
            }
        }
    }
}

async fn a_machine_that_failed_is_replaced(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let serves = shared("steps");
    let old = setup.lease(&serves).await;
    let machine = old.machine().clone();
    (setup.break_machine)(&machine).await.unwrap();
    // Also while somebody still has a lease on the old one.
    let new = setup.lease(&serves).await;
    assert_ne!(*new.machine(), machine);
    assert!(shows(&setup.page(new.machine()).await, "the steps"));
    assert_eq!(setup.in_ledger(&machine).await.state, MachineState::Gone);
    let again = setup.lease(&serves).await;
    assert_eq!(again.machine(), new.machine());

    // A test world is not repaired: what happened in it so far would be lost.
    let copy = WorldCopy {
        made_for: MadeFor::Check(version("steps")),
        app: steps,
        serves: serves.clone(),
        database: setup.database.clone(),
    };
    let world = setup.fleet.copy_world(&copy).await.unwrap();
    (setup.break_machine)(&world.app).await.unwrap();
    let lease = setup.fleet.lease(&World::Test(world.id), &serves).await;
    assert!(matches!(lease.err(), Some(FleetError::CannotStart { .. })));
}
