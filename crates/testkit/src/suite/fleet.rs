//! The suite for `Fleet`. `crates/fleet` runs it on the fake platform, and later on virtax.

use super::cases;
use super::guest::{get, shows};
use crate::build::{approved, built, epoch, main_app, person, point, release, update, version};
use crate::fleet::private;
use crate::ledger::{FakeLedger, LedgerCall, LedgerFault};
use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::AppSource;
use yours_core::ids::{MachineId, PointId, ReleaseId, TestWorldId};
use yours_core::lease::Lease;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::fleet::{
    Fleet, FleetError, MadeFor, NewBuild, Retire, SecondApp, WorldCopy,
};
use yours_core::ports::guest::{DialError, Dialer, Limits, Page, Workspace};
use yours_core::ports::ledger::{Ledger, OperationLog};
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

/// Where a `publish` is cut off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Its fork is there, and no point yet.
    Middle,
    /// The point is there, and all is written down. Only the answer is missing.
    Answer,
}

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
    /// With this text in the file, the health page computes for so many seconds.
    pub computes: fn(u64) -> String,
    /// With this one, it only waits for so many seconds.
    pub waits: fn(u64) -> String,
    /// A point of a database, for test worlds.
    pub database: PointId,
    /// Makes a new point with the test school of this release.
    pub make_school: MakeSchool,
    /// Begins a `copy_world` and ends it in the middle, as a crash does. `fleet` goes on. If only a
    /// new fleet can do that on the real side, `fleet` passes on to that one.
    pub crash_in_copy: CrashInCopy,
    /// Begins a `publish` and ends it there, as a crash does. Then as `crash_in_copy`.
    pub crash_in_publish: CrashInPublish,
    /// All that the platform has.
    pub everything: Everything,
}

pub type MakeSchool = Box<dyn for<'a> Fn(&'a ReleaseId) -> Answer<'a, PointId, FleetError>>;
pub type CrashInCopy = Box<dyn for<'a> Fn(&'a WorldCopy) -> Answer<'a, (), FleetError>>;
pub type CrashInPublish = Box<dyn for<'a> Fn(&'a NewBuild, Place) -> Answer<'a, (), FleetError>>;
pub type Everything = Box<dyn Fn() -> Answer<'static, Vec<String>, PlatformError>>;

pub type BreakMachine = Box<dyn for<'a> Fn(&'a MachineId) -> Answer<'a, (), PlatformError>>;

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        what_was_not_built_has_no_machine
        everyone_shares_the_main_app
        two_releases_stand_side_by_side
        a_retired_release_is_gone_and_its_forks_stay
        a_release_has_one_test_school
        a_test_school_has_one_release
        a_private_fork_is_for_one_person_version_and_epoch
        a_version_has_its_files_and_its_parent_has_not
        what_happens_in_a_fork_stays_there
        a_workspace_touches_no_version
        a_version_that_cannot_start_is_not_published
        a_version_with_a_slow_health_page_is_published
        a_test_world_has_machines_of_its_own
        a_test_world_can_have_two_apps
        all_worlds_for_one_thing_go_together
        a_half_made_world_goes_too
        a_half_made_world_goes_when_it_is_the_only_one
        a_retirement_of_worlds_can_fail_twice
        machines_go_and_the_version_stays
        only_forks_from_before_the_epoch_go
        a_retired_version_is_gone
        a_retirement_that_failed_can_be_repeated
        a_machine_that_failed_is_replaced
        what_nobody_heard_of_goes_with_its_version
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
        self.publish_approved(&build).await
    }

    /// A shared machine needs the record and the owner's "yes".
    async fn publish_approved(&self, new: &NewBuild) -> Result<PointId, FleetError> {
        let point = self.fleet.publish(new).await?;
        let mut record = built(new.version.as_str());
        if let Some(build) = &mut record.build {
            build.clean_point = point.clone();
        }
        self.ledger.save_version(&record).await?;
        self.ledger.approve(&approved(&record).unwrap()).await?;
        Ok(point)
    }

    /// The main app of `release-1`.
    async fn base(&self) -> PointId {
        self.build("release-1", &self.app).await.unwrap()
    }

    /// Builds a release, or asks for it again with the same school.
    async fn build(&self, id: &str, app: &AppSource) -> Result<PointId, FleetError> {
        let release = release(id);
        let school = match self.ledger.base(&release).await? {
            Some(base) => base.school,
            None => (self.make_school)(&release).await?,
        };
        self.fleet.build_base(&release, app, &school).await
    }

    fn copy_for(&self, made_for: MadeFor, app: &PointId) -> WorldCopy {
        WorldCopy {
            beside: None,
            made_for,
            app: app.clone(),
            serves: shared("steps"),
            database: self.database.clone(),
        }
    }

    async fn assert_gone(&self, machine: &MachineId) {
        assert_eq!(self.in_ledger(machine).await.state, MachineState::Gone);
        let page = self.try_page(machine, "/").await;
        assert!(matches!(page, Err(DialError::NotReached { .. })));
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
    let first = setup.base().await;
    let old = setup.lease(&main_app("release-1")).await;
    let second = setup.build("release-2", &setup.next_app).await.unwrap();
    assert_ne!(first, second);
    // Repeating it gives the same point, and a release never changes.
    assert_eq!(setup.base().await, first);
    let again = setup.build("release-2", &setup.next_app).await;
    assert_eq!(again, Ok(second));
    let other = setup.build("release-1", &setup.next_app).await;
    assert_eq!(other, Err(FleetError::OtherBase));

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
    setup.build("release-2", &setup.next_app).await.unwrap();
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

/// Nobody records a release without one, it never changes, and it goes with the release.
async fn a_release_has_one_test_school(setup: Setup) {
    let (one, two) = (release("release-1"), release("release-2"));
    let nowhere = point("no-such-point");
    let refused = setup.fleet.build_base(&one, &setup.app, &nowhere).await;
    assert_eq!(refused, Err(FleetError::NotBuilt));
    assert_eq!(setup.ledger.bases().await, Ok(vec![]));

    let before = (setup.everything)().await.unwrap();
    let school = (setup.make_school)(&one).await.unwrap();
    let base = setup.fleet.build_base(&one, &setup.app, &school).await;
    let base = base.unwrap();
    let row = setup.ledger.base(&one).await.unwrap().unwrap();
    assert_eq!((row.point, row.school), (base.clone(), school.clone()));
    let other = (setup.make_school)(&two).await.unwrap();
    let refused = setup.fleet.build_base(&one, &setup.app, &other).await;
    assert_eq!(refused, Err(FleetError::OtherBase));
    let row = setup.ledger.base(&one).await.unwrap().unwrap();
    assert_eq!(row.school, school);
    let built = setup.fleet.build_base(&two, &setup.next_app, &other).await;
    built.unwrap();

    let world = |app: &PointId, database: &PointId, id: &str| WorldCopy {
        beside: None,
        made_for: MadeFor::Check(version("steps")),
        app: app.clone(),
        serves: main_app(id),
        database: database.clone(),
    };
    let copy = world(&base, &school, "release-1");
    let made = setup.fleet.copy_world(&copy).await.unwrap();
    let what = Retire::World(made.id);
    setup.fleet.retire(&what).await.unwrap();
    for _ in 0..2 {
        setup
            .fleet
            .retire(&Retire::Release(one.clone()))
            .await
            .unwrap();
    }
    // The school of the other release is still there.
    let next = setup.ledger.base(&two).await.unwrap().unwrap();
    let left = world(&next.point, &school, "release-2");
    let gone = setup.fleet.copy_world(&left).await;
    assert_eq!(gone.err(), Some(FleetError::NotBuilt));
    let fine = world(&next.point, &next.school, "release-2");
    let made = setup.fleet.copy_world(&fine).await.unwrap();
    setup.fleet.retire(&Retire::World(made.id)).await.unwrap();
    setup.fleet.retire(&Retire::Release(two)).await.unwrap();
    assert_eq!((setup.everything)().await.unwrap(), before);
}

/// Otherwise the first release would take the school of the second one with it.
async fn a_test_school_has_one_release(setup: Setup) {
    let (one, two) = (release("release-1"), release("release-2"));
    let school = (setup.make_school)(&one).await.unwrap();
    let built = setup.fleet.build_base(&one, &setup.app, &school).await;
    built.unwrap();
    let before = (setup.everything)().await.unwrap();
    for app in [&setup.next_app, &setup.app] {
        let refused = setup.fleet.build_base(&two, app, &school).await;
        assert_eq!(refused, Err(FleetError::OtherBase));
        assert_eq!(setup.ledger.base(&two).await, Ok(None));
        assert_eq!((setup.everything)().await.unwrap(), before);
    }

    let app = setup.build("release-2", &setup.next_app).await.unwrap();
    setup.fleet.retire(&Retire::Release(one)).await.unwrap();
    let base = setup.ledger.base(&two).await.unwrap().unwrap();
    assert_eq!(base.point, app);
    let copy = WorldCopy {
        beside: None,
        made_for: MadeFor::Check(version("steps")),
        app,
        serves: main_app("release-2"),
        database: base.school,
    };
    let world = setup.fleet.copy_world(&copy).await.unwrap();
    setup.assert_front(&world.app, true).await;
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
    setup.publish_approved(&child).await.unwrap();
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

/// The test of a wish waits 10 seconds for the same page. A question that was given up goes on computing in the machine,
/// so asking often makes a slow page slower. What still can't start stands in docs/KNOWN.md.
async fn a_version_with_a_slow_health_page_is_published(setup: Setup) {
    let base = setup.base().await;
    let (computes, waits) = (setup.computes, setup.waits);
    for (id, text) in [
        ("computes-1", computes(1)),
        ("computes-3", computes(3)),
        ("computes-5", computes(5)),
        ("waits-8", waits(8)),
    ] {
        let built = setup.publish(id, &base, &text).await;
        assert!(built.is_ok(), "{id}: {built:?}");
    }
}

async fn a_test_world_has_machines_of_its_own(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let copy = WorldCopy {
        beside: None,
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

/// Both have the world's database, and `lease` tells them apart.
async fn a_test_world_can_have_two_apps(setup: Setup) {
    let (base, steps) = setup.with_steps("the steps").await;
    let before = (setup.everything)().await.unwrap();
    let wish = MadeFor::Check(version("steps"));
    let main = main_app("release-1");
    let copy = |app: PointId| WorldCopy {
        beside: Some(SecondApp {
            app,
            serves: main.clone(),
        }),
        ..setup.copy_for(wish.clone(), &steps)
    };
    let missing = setup.fleet.copy_world(&copy(point("no-such-point"))).await;
    assert_eq!(missing.err(), Some(FleetError::NotBuilt));
    assert_eq!((setup.everything)().await.unwrap(), before);

    // Removed by its name, by what it was made for, and half made.
    for number in 0..3 {
        let mut machines = Vec::new();
        let mut what = Retire::Worlds(wish.clone());
        if number == 2 {
            (setup.crash_in_copy)(&copy(base.clone())).await.unwrap();
        } else {
            let made = setup.fleet.copy_world(&copy(base.clone())).await.unwrap();
            let second = made.beside.unwrap();
            assert_eq!(second.serves, main);
            assert!(shows(&setup.page(&made.app).await, "the steps"));
            setup.assert_front(&second.app, false).await;
            let world = World::Test(made.id.clone());
            for (machine, serves) in [(&made.app, &shared("steps")), (&second.app, &main)] {
                let record = setup.in_ledger(machine).await;
                assert_eq!(record.world, world);
                assert_eq!(record.purpose, Purpose::App(serves.clone()));
                let lease = setup.fleet.lease(&world, serves).await;
                assert_eq!(lease.unwrap().machine(), machine);
            }
            if number == 0 {
                what = Retire::World(made.id);
            }
            machines = vec![made.app, made.database, second.app];
        }
        setup.fleet.retire(&what).await.unwrap();
        for machine in &machines {
            setup.assert_gone(machine).await;
        }
        assert_eq!((setup.everything)().await.unwrap(), before, "{number}");
    }
}

/// Two for one wish, and one each for another wish and an update.
async fn all_worlds_for_one_thing_go_together(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let before = (setup.everything)().await.unwrap();
    let wish = MadeFor::Check(version("steps"));
    // The same name for something else is something else.
    let others = [
        MadeFor::Check(version("other")),
        MadeFor::Update(update("steps")),
    ];
    let make = async |made_for: &MadeFor| {
        let copy = setup.copy_for(made_for.clone(), &steps);
        setup.fleet.copy_world(&copy).await.unwrap()
    };
    let nothing = setup.fleet.retire(&Retire::Worlds(wish.clone())).await;
    nothing.unwrap();
    let stay = [make(&others[0]).await, make(&others[1]).await];
    let without_mine = (setup.everything)().await.unwrap();
    let mine = [make(&wish).await, make(&wish).await];
    for _ in 0..2 {
        let what = Retire::Worlds(wish.clone());
        setup.fleet.retire(&what).await.unwrap();
        for world in &mine {
            setup.assert_gone(&world.app).await;
            setup.assert_gone(&world.database).await;
            let id = World::Test(world.id.clone());
            let lease = setup.fleet.lease(&id, &shared("steps")).await;
            assert_eq!(lease.err(), Some(FleetError::NotBuilt));
        }
        // The databases of the others too.
        assert_eq!((setup.everything)().await.unwrap(), without_mine);
        for world in &stay {
            for machine in [&world.app, &world.database] {
                let state = setup.in_ledger(machine).await.state;
                assert_eq!(state, MachineState::Running);
            }
            assert!(shows(&setup.page(&world.app).await, "the steps"));
            let id = World::Test(world.id.clone());
            let lease = setup.fleet.lease(&id, &shared("steps")).await;
            assert_eq!(*lease.unwrap().machine(), world.app);
        }
    }
    for made_for in others {
        let what = Retire::Worlds(made_for);
        setup.fleet.retire(&what).await.unwrap();
    }
    assert_eq!((setup.everything)().await.unwrap(), before);
}

/// Nobody got its name. The next try begins from nothing, also when the ledger fails at first.
async fn a_half_made_world_goes_too(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let before = (setup.everything)().await.unwrap();
    let wish = MadeFor::Check(version("steps"));
    let copy = setup.copy_for(wish.clone(), &steps);
    let other = MadeFor::Update(update("update-1"));
    let faults = [
        None,
        Some((LedgerCall::ReadOperation, LedgerFault::Fails)),
        Some((LedgerCall::Read, LedgerFault::Fails)),
        Some((LedgerCall::Save, LedgerFault::Fails)),
        Some((LedgerCall::Save, LedgerFault::FailsButDone)),
        Some((LedgerCall::SaveOperation, LedgerFault::Fails)),
        Some((LedgerCall::SaveOperation, LedgerFault::FailsButDone)),
    ];
    for fault in faults {
        (setup.crash_in_copy)(&copy).await.unwrap();
        let whole = setup.fleet.copy_world(&copy).await.unwrap();
        let half = (setup.everything)().await.unwrap();
        let what = Retire::Worlds(other.clone());
        setup.fleet.retire(&what).await.unwrap();
        assert_eq!((setup.everything)().await.unwrap(), half, "not its own");

        let what = Retire::Worlds(wish.clone());
        if let Some((call, fault)) = fault {
            setup.ledger.faults.next(call, fault);
            // A fleet that finds out by itself what happened may succeed at once.
            if setup.fleet.retire(&what).await.is_ok() {
                assert_eq!((setup.everything)().await.unwrap(), before);
            }
        }
        setup.fleet.retire(&what).await.unwrap();
        assert_eq!((setup.everything)().await.unwrap(), before, "{fault:?}");
        setup.assert_gone(&whole.app).await;
        let rows = setup.ledger.machines().await.unwrap();
        let is_left = |row: &MachineRecord| {
            matches!(row.world, World::Test(_)) && row.state != MachineState::Gone
        };
        assert!(!rows.iter().any(is_left), "{fault:?}");
    }
}

/// No finished world leads to it.
async fn a_half_made_world_goes_when_it_is_the_only_one(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let before = (setup.everything)().await.unwrap();
    let wish = MadeFor::Check(version("steps"));
    let copy = setup.copy_for(wish.clone(), &steps);
    (setup.crash_in_copy)(&copy).await.unwrap();
    assert_ne!((setup.everything)().await.unwrap(), before);
    for _ in 0..2 {
        let what = Retire::Worlds(wish.clone());
        setup.fleet.retire(&what).await.unwrap();
        assert_eq!((setup.everything)().await.unwrap(), before);
        assert_eq!(setup.ledger.open_operations().await, Ok(vec![]));
    }
}

/// Each time, one more machine is written down as gone, and the answer gets lost. The third try has
/// to find the world although none of its machines is left.
async fn a_retirement_of_worlds_can_fail_twice(setup: Setup) {
    let (_, steps) = setup.with_steps("the steps").await;
    let before = (setup.everything)().await.unwrap();
    let wish = MadeFor::Check(version("steps"));
    let copy = setup.copy_for(wish.clone(), &steps);
    let world = setup.fleet.copy_world(&copy).await.unwrap();
    let what = Retire::Worlds(wish);
    for _ in 0..2 {
        let fault = LedgerFault::FailsButDone;
        setup.ledger.faults.next(LedgerCall::Save, fault);
        // A fleet that finds out by itself what happened may succeed at once.
        let _may_fail = setup.fleet.retire(&what).await;
    }
    setup.fleet.retire(&what).await.unwrap();
    assert_eq!((setup.everything)().await.unwrap(), before);
    setup.assert_gone(&world.app).await;
    setup.assert_gone(&world.database).await;
    assert_eq!(setup.ledger.open_operations().await, Ok(vec![]));
    let id = World::Test(world.id);
    let lease = setup.fleet.lease(&id, &shared("steps")).await;
    assert_eq!(lease.err(), Some(FleetError::NotBuilt));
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

async fn only_forks_from_before_the_epoch_go(setup: Setup) {
    setup.with_steps("the steps").await;
    let mut machines = Vec::new();
    for serves in [
        lease_for("ana", "steps", 2),
        lease_for("ana", "steps", 3),
        lease_for("ana", "steps", 4),
        lease_for("ben", "steps", 2),
        lease_for("eva", "steps", 1),
        shared("steps"),
        main_app("release-1"),
    ] {
        let lease = setup.lease(&serves).await;
        machines.push(lease.machine().clone());
        lease.finish();
    }
    // Ana has the epoch 3 now and tries something with the epoch 4. Nobody says anything about Eva.
    let now = [(person("ana"), epoch(3)), (person("ben"), epoch(2))];
    for _ in 0..2 {
        let what = Retire::OldForks(now.clone().into());
        setup.fleet.retire(&what).await.unwrap();
        for (number, machine) in machines.iter().enumerate() {
            let state = setup.in_ledger(machine).await.state;
            let expected = match number {
                0 => MachineState::Gone,
                _ => MachineState::Running,
            };
            assert_eq!(state, expected, "machine {number}");
        }
    }
    let again = setup.lease(&lease_for("ana", "steps", 3)).await;
    assert_eq!(*again.machine(), machines[1]);
}

async fn a_retired_version_is_gone(setup: Setup) {
    setup.base().await;
    let before = (setup.everything)().await.unwrap();
    setup.with_steps("the steps").await;
    let old = setup.lease(&shared("steps")).await;
    let machine = old.machine().clone();
    old.finish();
    for _ in 0..2 {
        let what = Retire::Version(version("steps"));
        setup.fleet.retire(&what).await.unwrap();
        assert_eq!((setup.everything)().await.unwrap(), before);
        // Its record stays, and names no point that is gone.
        let row = setup.ledger.version(&version("steps")).await;
        assert_eq!(row.unwrap().unwrap().build, None);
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
            beside: None,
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
        beside: None,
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

/// Only the ledger and the labels can lead to it. Each try to publish leaves something of its own.
async fn what_nobody_heard_of_goes_with_its_version(setup: Setup) {
    let base = setup.base().await;
    let other = setup.publish("other", &base, "the other one").await;
    other.unwrap();
    let before = (setup.everything)().await.unwrap();
    let new = NewBuild {
        version: version("steps"),
        parent: base,
        files: setup.text("the steps"),
    };
    let (mine, others) = (version("steps"), version("no-such-version"));
    let (mine, others) = (Retire::Version(mine), Retire::Version(others));
    let (middle, answer) = (Place::Middle, Place::Answer);
    for places in [vec![middle], vec![answer], vec![answer, middle, answer]] {
        for (is_published, fails) in [(false, false), (true, false), (true, true)] {
            let when = format!("{places:?}, published: {is_published}, fails: {fails}");
            for place in &places {
                (setup.crash_in_publish)(&new, *place).await.unwrap();
            }
            if is_published {
                setup.publish_approved(&new).await.unwrap();
            }
            let left = (setup.everything)().await.unwrap();
            assert_ne!(left, before, "{when}");
            setup.fleet.retire(&others).await.unwrap();
            assert_eq!((setup.everything)().await.unwrap(), left, "{when}");
            if fails {
                let (call, fault) = (LedgerCall::Read, LedgerFault::Fails);
                setup.ledger.faults.next(call, fault);
                // If it succeeds all the same, everything is gone.
                if setup.fleet.retire(&mine).await.is_ok() {
                    assert_eq!((setup.everything)().await.unwrap(), before, "{when}");
                }
            }
            setup.fleet.retire(&mine).await.unwrap();
            assert_eq!((setup.everything)().await.unwrap(), before, "{when}");
            assert_eq!(setup.ledger.open_operations().await, Ok(vec![]), "{when}");
            let lease = setup.fleet.lease(&World::Live, &shared("steps")).await;
            assert_eq!(lease.err(), Some(FleetError::NotBuilt), "{when}");
        }
    }
    let lease = setup.fleet.lease(&World::Live, &shared("other")).await;
    assert!(shows(
        &setup.page(lease.unwrap().machine()).await,
        "the other one"
    ));
}
