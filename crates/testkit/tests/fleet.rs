//! The fake fleet.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::thread;
use yours_core::access::PersonAccess;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::lease::GivenBack;
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, WorldCopy};
use yours_core::ports::guest::Workspace;
use yours_core::ports::live::{AccessChange, Gate, LiveStore, ReleaseState};
use yours_core::ports::platform::{Machines, Phase, PlatformError};
use yours_core::serves::{Serves, World};
use yours_testkit::build::{file, person, release, school_time, version, wish};
use yours_testkit::fleet::{FakeFleet, FleetCall, FleetFault, SIZE};
use yours_testkit::guest::{BROKEN, Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault, Server, Strange};
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;
use yours_testkit::{run, suite};

struct Fakes {
    fleet: Arc<FakeFleet>,
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    app: AppSource,
}

fn fakes() -> Fakes {
    let platform = Arc::new(FakePlatform::default());
    let ledger = Arc::new(FakeLedger::default());
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let clock = Arc::new(FakeClock::new(school_time()));
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock).with_live(live.clone());
    let reference = ImageRef::new(format!("class-app@sha256:{}", "a".repeat(64))).unwrap();
    let app = AppSource::Image { reference };
    let inside = Inside::default();
    fleet.add_app(&app, Arc::new(PlainApp), inside).unwrap();
    Fakes {
        fleet: Arc::new(fleet),
        platform,
        ledger,
        live,
        app,
    }
}

fn shared(id: &str) -> Serves {
    let version = version(id);
    Serves::Shared { version }
}

#[test]
fn the_fake_passes_the_suite() {
    run(suite::fleet::run(async || {
        let fakes = fakes();
        suite::fleet::Setup {
            database: fakes.fleet.capture_database().await.unwrap(),
            fleet: fakes.fleet,
            dialer: fakes.platform.clone(),
            workspace: fakes.platform,
            ledger: fakes.ledger,
            app: fakes.app,
            file: file("pages/new.php", "").path,
            address: "/new".to_owned(),
            broken: BROKEN.to_owned(),
        }
    }));
}

#[test]
fn a_lease_ends_once_and_tells_how() {
    run(async {
        let Fakes { fleet, app, .. } = fakes();
        fleet.build_base(&app).await.unwrap();
        let one = fleet.lease(&World::Live, &Serves::Everyone).await.unwrap();
        let two = fleet.lease(&World::Live, &Serves::Everyone).await.unwrap();
        let machine = one.machine().clone();
        assert_eq!(fleet.open_leases(&machine), 2);
        one.finish();
        assert_eq!(fleet.put_idle_to_sleep().await, Ok(vec![]));
        drop(two);
        assert_eq!(fleet.open_leases(&machine), 0);
        let ends = [GivenBack::Finished, GivenBack::Abandoned];
        assert_eq!(fleet.given_back(), ends.map(|how| (machine.clone(), how)));
        let asleep = fleet.put_idle_to_sleep().await;
        assert_eq!(asleep, Ok(vec![machine.clone()]));
        let again = fleet.lease(&World::Live, &Serves::Everyone).await.unwrap();
        assert_eq!(*again.machine(), machine, "it was woken");
    });
}

/// Room for two machines. The one that was used longest ago gives way.
#[test]
fn a_full_server_puts_the_longest_idle_machine_to_sleep() {
    run(async {
        let fakes = fakes();
        let Fakes { fleet, app, .. } = &fakes;
        fleet.build_base(app).await.unwrap();
        for id in ["a", "b", "c"] {
            let build = yours_core::ports::fleet::NewBuild {
                version: version(id),
                parent: yours_core::serves::AppVersion::Main,
                files: vec![],
            };
            fleet.publish(&build).await.unwrap();
        }
        fakes.platform.set_server(Server {
            total_bytes: 2 * SIZE.memory_bytes,
            system_bytes: 0,
            ..Server::default()
        });
        let lease = async |id: &str| fleet.lease(&World::Live, &shared(id)).await;
        let (a, b) = (lease("a").await.unwrap(), lease("b").await.unwrap());
        assert_eq!(lease("c").await.err(), Some(FleetError::Full));
        let (first, second) = (a.machine().clone(), b.machine().clone());
        drop((a, b));
        drop(lease("a").await.unwrap());
        let c = lease("c").await.unwrap();
        assert_eq!(fakes.platform.phase(&first).await, Ok(Phase::Running));
        assert_eq!(fakes.platform.phase(&second).await, Ok(Phase::Asleep));
        let a = lease("a").await.unwrap();
        assert_eq!(*a.machine(), first);
        assert_eq!(lease("b").await.err(), Some(FleetError::Full));
        drop(c);
        assert_eq!(*lease("b").await.unwrap().machine(), second);
    });
}

#[test]
fn a_failed_start_leaves_nothing_behind() {
    run(async {
        let fakes = fakes();
        let Fakes { fleet, app, .. } = &fakes;
        fleet.build_base(app).await.unwrap();
        let before = fakes.platform.everything();
        for call in [
            PlatformCall::CreateNetwork,
            PlatformCall::CopyBootDisk,
            PlatformCall::Fork,
            PlatformCall::Arrived,
            PlatformCall::Send,
        ] {
            fakes.platform.faults.next(call, PlatformFault::LostButDone);
            let lease = fleet.lease(&World::Live, &Serves::Everyone).await;
            lease.unwrap_err();
            assert_eq!(fakes.platform.everything(), before, "{call:?}");
        }
        fakes
            .platform
            .strange
            .next(PlatformCall::Fork, Strange::Late);
        let lease = fleet.lease(&World::Live, &Serves::Everyone).await;
        lease.unwrap_err();
        assert_eq!(fakes.platform.everything(), before);
        drop(fleet.lease(&World::Live, &Serves::Everyone).await.unwrap());
    });
}

#[test]
fn a_planned_failure_happens_or_not_as_it_says() {
    run(async {
        for (fault, happened) in [
            (FleetFault::Full, false),
            (FleetFault::CannotStart, false),
            (FleetFault::Lost, false),
            (FleetFault::LostButDone, true),
            (FleetFault::StillStarting, true),
        ] {
            let Fakes {
                fleet,
                app,
                platform,
                ..
            } = fakes();
            fleet.build_base(&app).await.unwrap();
            let before = platform.everything().len();
            fleet.faults.next(FleetCall::Lease, fault);
            let error = fleet.lease(&World::Live, &Serves::Everyone).await;
            let error = error.unwrap_err();
            let fits = match fault {
                FleetFault::Full => error == FleetError::Full,
                FleetFault::CannotStart => matches!(error, FleetError::CannotStart { .. }),
                FleetFault::StillStarting => error == FleetError::StillStarting,
                FleetFault::Lost | FleetFault::LostButDone => {
                    matches!(error, FleetError::Platform(PlatformError::Unknown { .. }))
                }
            };
            assert!(fits, "{fault:?}");
            assert_eq!(platform.everything().len() > before, happened, "{fault:?}");
            drop(fleet.lease(&World::Live, &Serves::Everyone).await.unwrap());
        }
    });
}

#[test]
fn many_threads_get_the_same_machine() {
    let Fakes { fleet, app, .. } = fakes();
    run(fleet.build_base(&app)).unwrap();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let fleet = fleet.clone();
            thread::spawn(move || {
                let lease = run(fleet.lease(&World::Live, &Serves::Everyone)).unwrap();
                lease.machine().clone()
            })
        })
        .collect();
    let mut machines: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    machines.dedup();
    assert_eq!(machines.len(), 1);
}

/// The base of the next release is built and tested while everyone still uses the old one.
#[test]
fn a_second_base_is_not_the_main_app_before_a_test_says_so() {
    run(async {
        let Fakes {
            fleet,
            app,
            platform,
            ..
        } = fakes();
        fleet.build_base(&app).await.unwrap();
        let reference = ImageRef::new(format!("class-app@sha256:{}", "b".repeat(64))).unwrap();
        let next = AppSource::Image { reference };
        let broken = file("pages/home.php", BROKEN);
        let inside = Inside {
            files: [(broken.path, broken.content)].into(),
            ..Inside::default()
        };
        fleet.add_app(&next, Arc::new(PlainApp), inside).unwrap();
        let base = fleet.build_base(&next).await;
        assert!(matches!(base, Err(FleetError::CannotStart { .. })));
        let home = file("pages/home.php", "release 2");
        let inside = Inside {
            files: [(home.path, home.content)].into(),
            ..Inside::default()
        };
        fleet.add_app(&next, Arc::new(PlainApp), inside).unwrap();
        let base = fleet.build_base(&next).await.unwrap();
        let page = file("pages/home.php", "").path;
        let has_page = async || {
            let lease = fleet.lease(&World::Live, &Serves::Everyone).await.unwrap();
            let files = platform.read_all(lease.machine()).await.unwrap();
            (
                lease.machine().clone(),
                files.iter().any(|one| one.path == page),
            )
        };
        let (old, new_app) = has_page().await;
        assert!(!new_app);
        fleet.make_main(&base).await.unwrap();
        let (new, new_app) = has_page().await;
        assert!(new_app && new != old);
        platform.address(&old).unwrap_err();
    });
}

#[test]
fn a_test_world_starts_with_the_rows_of_its_point_and_a_closed_gate() {
    run(async {
        let Fakes {
            fleet, app, live, ..
        } = fakes();
        let base = fleet.build_base(&app).await.unwrap();
        let database = fleet.capture_database().await.unwrap();
        let (ana, moves) = (person("pupil-1"), AccessChange::MoveTo(wish("steps")));
        let moved = live
            .change_access(&World::Live, &ana, &moves, school_time())
            .await;
        moved.unwrap();
        let copy = WorldCopy {
            made_for: MadeFor::Check(version("steps")),
            app: base,
            database,
        };
        let world = fleet.copy_world(&copy).await.unwrap();
        let world = World::Test(world.id);
        assert_eq!(live.gate(&world).await, Ok(Gate::Closed));
        assert_eq!(live.gate(&World::Live).await, Ok(Gate::Open));
        let access = live.access(&world, &ana).await.unwrap();
        assert_eq!(access, Some(PersonAccess::new_person()));
    });
}
