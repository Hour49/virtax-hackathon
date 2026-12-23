//! The suite for `Fleet`. `crates/fleet` runs it on the fake platform, and later on virtax.

use super::cases;
use super::guest::{get, shows};
use crate::build::{epoch, person, version, wish};
use crate::fleet::private;
use std::sync::Arc;
use std::time::Duration;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::AppSource;
use yours_core::ids::{MachineId, PointId, TestWorldId};
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, NewBuild, Retire, WorldCopy};
use yours_core::ports::guest::{Dialer, Limits, Page, Workspace};
use yours_core::ports::ledger::Ledger;
use yours_core::serves::{AppVersion, Serves, World};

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
    pub ledger: Arc<dyn Ledger>,
    pub app: AppSource,
    /// The app shows the text of this file at `address`. The main app does not have it.
    pub file: FilePath,
    pub address: String,
    /// With this text in the file, the app does not start.
    pub broken: String,
    /// A point of a database, for test worlds.
    pub database: PointId,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        what_was_not_built_has_no_machine
        everyone_shares_the_main_app
        a_private_fork_is_for_one_person_version_and_epoch
        a_version_has_its_files_and_its_parent_has_not
        what_happens_in_a_fork_stays_there
        a_workspace_touches_no_version
        a_version_that_cannot_start_is_not_published
        a_test_world_has_machines_of_its_own
        machines_go_and_the_version_stays
        a_retired_version_is_gone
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

    async fn publish(
        &self,
        id: &str,
        parent: AppVersion,
        text: &str,
    ) -> Result<PointId, FleetError> {
        let build = NewBuild {
            version: version(id),
            parent,
            files: self.text(text),
        };
        self.fleet.publish(&build).await
    }

    /// The main app, and the version `steps` that shows this text.
    async fn with_steps(&self, text: &str) -> (PointId, PointId) {
        let base = self.fleet.build_base(&self.app).await.unwrap();
        let steps = self.publish("steps", AppVersion::Main, text).await;
        (base, steps.unwrap())
    }

    async fn lease(&self, serves: &Serves) -> Lease {
        self.fleet.lease(&World::Live, serves).await.unwrap()
    }

    async fn page(&self, machine: &MachineId) -> Page {
        let limits = Limits {
            time: Duration::from_secs(10),
            bytes: 1 << 20,
        };
        let request = get(&self.address);
        self.dialer.send(machine, &request, limits).await.unwrap()
    }

    async fn in_ledger(&self, machine: &MachineId) -> MachineRecord {
        self.ledger.machine(machine).await.unwrap().unwrap()
    }
}

async fn what_was_not_built_has_no_machine(setup: Setup) {
    let lease = async |serves: &Serves| setup.fleet.lease(&World::Live, serves).await.err();
    let not_built = Some(FleetError::NotBuilt);
    assert_eq!(lease(&Serves::Everyone).await, not_built);
    setup.fleet.build_base(&setup.app).await.unwrap();
    assert_eq!(lease(&Serves::Everyone).await, None);
    assert_eq!(lease(&shared("steps")).await, not_built);
    assert_eq!(lease(&lease_for("ana", "steps", 2)).await, not_built);
    let child = setup.publish("child", wish("steps"), "x").await;
    assert_eq!(child, Err(FleetError::NotBuilt));
    let workspace = setup.fleet.workspace(&wish("steps")).await.err();
    assert_eq!(workspace, not_built);
}

async fn everyone_shares_the_main_app(setup: Setup) {
    setup.fleet.build_base(&setup.app).await.unwrap();
    let (one, two) = (
        setup.lease(&Serves::Everyone).await,
        setup.lease(&Serves::Everyone).await,
    );
    assert_eq!(one.machine(), two.machine());
    assert_ne!(setup.page(one.machine()).await.status, 200, "no such page");
    let record = setup.in_ledger(one.machine()).await;
    assert_eq!(record.state, MachineState::Running);
    assert_eq!(record.world, World::Live);
    assert_eq!(record.purpose, Purpose::App(Serves::Everyone));

    let machine = one.machine().clone();
    one.finish();
    drop(two);
    let again = setup.lease(&Serves::Everyone).await;
    assert_eq!(*again.machine(), machine);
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
        Serves::Everyone,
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
    let child = setup.publish("child", wish("steps"), "the child").await;
    let points = [base, steps, child.unwrap()];
    assert!(points[0] != points[1] && points[1] != points[2] && points[0] != points[2]);

    let main = setup.lease(&Serves::Everyone).await;
    assert_ne!(setup.page(main.machine()).await.status, 200);
    let steps = setup.lease(&shared("steps")).await;
    assert!(shows(&setup.page(steps.machine()).await, "the steps"));
    let child = setup.lease(&shared("child")).await;
    assert!(shows(&setup.page(child.machine()).await, "the child"));
}

/// Neither another person's fork nor a version that is built later has any of it.
async fn what_happens_in_a_fork_stays_there(setup: Setup) {
    setup.with_steps("the steps").await;
    let ana = setup.lease(&lease_for("ana", "steps", 2)).await;
    let private = setup.text("the secret of ana");
    let written = setup.workspace.write(ana.machine(), &private).await;
    written.unwrap();
    assert!(shows(&setup.page(ana.machine()).await, "the secret"));

    let bea = setup.lease(&lease_for("bea", "steps", 2)).await;
    assert!(shows(&setup.page(bea.machine()).await, "the steps"));
    let child = NewBuild {
        version: version("child"),
        parent: wish("steps"),
        files: vec![],
    };
    setup.fleet.publish(&child).await.unwrap();
    let child = setup.lease(&shared("child")).await;
    assert!(shows(&setup.page(child.machine()).await, "the steps"));
}

async fn a_workspace_touches_no_version(setup: Setup) {
    setup.with_steps("the steps").await;
    let workspace = setup.fleet.workspace(&wish("steps")).await.unwrap();
    let machine = workspace.machine().clone();
    assert!(shows(&setup.page(&machine).await, "the steps"));
    let record = setup.in_ledger(&machine).await;
    let from = wish("steps");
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
    setup.fleet.build_base(&setup.app).await.unwrap();
    let broken = setup.broken.clone();
    let built = setup.publish("steps", AppVersion::Main, &broken).await;
    assert!(matches!(built, Err(FleetError::CannotStart { .. })));
    let lease = setup.fleet.lease(&World::Live, &shared("steps")).await;
    assert_eq!(lease.err(), Some(FleetError::NotBuilt));
}

async fn a_test_world_has_machines_of_its_own(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let copy = WorldCopy {
        made_for: MadeFor::Check(version("steps")),
        app: steps,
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
    assert!(record.world == world && matches!(record.purpose, Purpose::App(_)));
    let record = setup.in_ledger(&one.database).await;
    assert_eq!(
        (record.world, record.purpose),
        (world.clone(), Purpose::Database)
    );
    let lease = setup.fleet.lease(&world, &shared("steps")).await;
    assert_eq!(*lease.unwrap().machine(), one.app);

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
    let main = setup.lease(&Serves::Everyone).await;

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
