//! The fake fleet.
#![allow(clippy::unwrap_used)]

use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::thread;
use yours_core::access::PersonAccess;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::PointId;
use yours_core::lease::GivenBack;
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::{Fleet, FleetError, MadeFor, NewBuild, Retire, WorldCopy};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, Gate, LiveStore, ReleaseState};
use yours_core::ports::platform::{Machines, Phase, PlatformError};
use yours_core::serves::{Serves, World};
use yours_testkit::build::{file, main_app, person, release, school_time, version, wish};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, FleetCall, FleetFault, SIZE};
use yours_testkit::guest::{BROKEN, Inside, PlainApp, computes, waits};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::live::FakeLive;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault, Server, Strange};
use yours_testkit::school::School;
use yours_testkit::suite::fleet::Place;
use yours_testkit::system::FakeClock;
use yours_testkit::{run, suite};

struct Fakes {
    fleet: Arc<FakeFleet>,
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    app: AppSource,
    next_app: AppSource,
}

const FRONTS: [&str; 2] = ["the first app", "the next app"];

fn fakes() -> Fakes {
    let platform = Arc::new(FakePlatform::default());
    let ledger = Arc::new(FakeLedger::default());
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let clock = Arc::new(FakeClock::new(school_time()));
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock).with_live(live.clone());
    let [app, next_app] = ["a", "b"].map(|letter| {
        let image = format!("class-app@sha256:{}", letter.repeat(64));
        let reference = ImageRef::new(image).unwrap();
        AppSource::Image { reference }
    });
    for (app, front) in [(&app, FRONTS[0]), (&next_app, FRONTS[1])] {
        let home = file("pages/home.php", front);
        let inside = Inside {
            files: [(home.path, home.content)].into(),
            ..Inside::default()
        };
        fleet.add_app(app, Arc::new(PlainApp), inside).unwrap();
    }
    Fakes {
        fleet: Arc::new(fleet),
        platform,
        ledger,
        live,
        app,
        next_app,
    }
}

/// With a new test school.
async fn build(fleet: &FakeFleet, id: &str, app: &AppSource) -> Result<PointId, FleetError> {
    let release = release(id);
    let school = fleet.capture_school(&release).await?;
    fleet.build_base(&release, app, &school).await
}

fn shared(id: &str) -> Serves {
    let version = version(id);
    Serves::Shared { version }
}

#[test]
fn the_fake_passes_the_suite() {
    run(suite::fleet::run(async || {
        let fakes = fakes();
        let platform = fakes.platform.clone();
        let there = fakes.platform.clone();
        let (makes, crashes) = (fakes.fleet.clone(), fakes.fleet.clone());
        let (publishes, all) = (fakes.fleet.clone(), fakes.platform.clone());
        suite::fleet::Setup {
            make_school: Box::new(move |release| {
                let fleet = makes.clone();
                Box::pin(async move { fleet.capture_school(release).await })
            }),
            crash_in_copy: Box::new(move |copy| {
                crashes.faults.next(FleetCall::CopyWorld, FleetFault::Crash);
                let mut context = Context::from_waker(Waker::noop());
                let half = crashes.copy_world(copy).as_mut().poll(&mut context);
                assert!(half.is_pending());
                Box::pin(async { Ok(()) })
            }),
            crash_in_publish: Box::new(move |new, place| {
                let fault = match place {
                    Place::Middle => FleetFault::Crash,
                    Place::Answer => FleetFault::LostButDone,
                };
                publishes.faults.next(FleetCall::Publish, fault);
                let machines = || {
                    let all = all.everything();
                    all.iter().filter(|id| id.starts_with("machine")).count()
                };
                let before = machines();
                let mut context = Context::from_waker(Waker::noop());
                let half = publishes.publish(new).as_mut().poll(&mut context);
                assert_eq!(half.is_pending(), place == Place::Middle);
                assert_eq!(machines() - before, usize::from(half.is_pending()));
                Box::pin(async { Ok(()) })
            }),
            everything: Box::new(move || {
                let everything = there.everything();
                Box::pin(async { Ok(everything) })
            }),
            break_machine: Box::new(move |machine| {
                let broken = platform.break_machine(machine);
                Box::pin(async { broken })
            }),
            database: fakes.fleet.capture_database().await.unwrap(),
            fleet: fakes.fleet,
            dialer: fakes.platform.clone(),
            workspace: fakes.platform,
            ledger: fakes.ledger,
            app: fakes.app,
            next_app: fakes.next_app,
            fronts: FRONTS.map(str::to_owned),
            file: file("pages/new.php", "").path,
            address: "/new".to_owned(),
            broken: BROKEN.to_owned(),
            computes,
            waits,
        }
    }));
}

#[test]
fn a_lease_ends_once_and_tells_how() {
    run(async {
        let Fakes { fleet, app, .. } = fakes();
        build(&fleet, "release-1", &app).await.unwrap();
        let one = fleet
            .lease(&World::Live, &main_app("release-1"))
            .await
            .unwrap();
        let two = fleet
            .lease(&World::Live, &main_app("release-1"))
            .await
            .unwrap();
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
        let again = fleet
            .lease(&World::Live, &main_app("release-1"))
            .await
            .unwrap();
        assert_eq!(*again.machine(), machine, "it was woken");
    });
}

/// Room for two machines. The one that was used longest ago gives way.
#[test]
fn a_full_server_puts_the_longest_idle_machine_to_sleep() {
    run(async {
        let fakes = fakes();
        let Fakes { fleet, app, .. } = &fakes;
        let base = build(fleet, "release-1", app).await.unwrap();
        for id in ["a", "b", "c"] {
            let build = NewBuild {
                version: version(id),
                parent: base.clone(),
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

/// Three places: one is free, one is idle, and somebody uses the other one.
#[test]
fn the_room_for_worlds_has_the_idle_machines_in_it() {
    run(async {
        let fakes = fakes();
        let Fakes { fleet, app, .. } = &fakes;
        let base = build(fleet, "release-1", app).await.unwrap();
        for id in ["a", "b"] {
            let build = NewBuild {
                version: version(id),
                parent: base.clone(),
                files: vec![],
            };
            fleet.publish(&build).await.unwrap();
        }
        fakes.platform.set_server(Server {
            total_bytes: 3 * SIZE.memory_bytes,
            system_bytes: 0,
            ..Server::default()
        });
        let _used = fleet.lease(&World::Live, &shared("a")).await.unwrap();
        drop(fleet.lease(&World::Live, &shared("b")).await.unwrap());
        for (worlds, fits) in [(1, true), (2, false)] {
            let room = fleet.free_room().await.unwrap();
            let (needs, there) = (room.taken_by(worlds), room.with_idle());
            assert_eq!(needs, 2 * worlds as u64 * SIZE.memory_bytes);
            assert_eq!(there, 2 * SIZE.memory_bytes);
            assert_eq!(needs <= there, fits);
        }
    });
}

/// The same three places.
#[test]
fn what_is_idle_is_told_apart_from_what_is_free() {
    run(async {
        let fakes = fakes();
        let Fakes { fleet, app, .. } = &fakes;
        let base = build(fleet, "release-1", app).await.unwrap();
        for id in ["a", "b"] {
            let build = NewBuild {
                version: version(id),
                parent: base.clone(),
                files: vec![],
            };
            fleet.publish(&build).await.unwrap();
        }
        fakes.platform.set_server(Server {
            total_bytes: 3 * SIZE.memory_bytes,
            system_bytes: 0,
            ..Server::default()
        });
        let _used = fleet.lease(&World::Live, &shared("a")).await.unwrap();
        let idle = fleet.lease(&World::Live, &shared("b")).await.unwrap();
        let machine = idle.machine().clone();
        drop(idle);
        let free = async || {
            let room = fleet.free_room().await.unwrap();
            (
                room.bytes / SIZE.memory_bytes,
                room.idle_bytes / SIZE.memory_bytes,
            )
        };
        assert_eq!(free().await, (1, 1));
        fakes.platform.sleep(&machine).await.unwrap();
        assert_eq!(free().await, (2, 0));
    });
}

#[test]
fn a_failed_start_leaves_nothing_behind() {
    run(async {
        let fakes = fakes();
        let Fakes { fleet, app, .. } = &fakes;
        build(fleet, "release-1", app).await.unwrap();
        let before = fakes.platform.everything();
        for call in [
            PlatformCall::CreateNetwork,
            PlatformCall::CopyBootDisk,
            PlatformCall::Fork,
            PlatformCall::Arrived,
            PlatformCall::Send,
        ] {
            fakes.platform.faults.next(call, PlatformFault::LostButDone);
            let lease = fleet.lease(&World::Live, &main_app("release-1")).await;
            lease.unwrap_err();
            assert_eq!(fakes.platform.everything(), before, "{call:?}");
        }
        fakes
            .platform
            .strange
            .next(PlatformCall::Fork, Strange::Late);
        let lease = fleet.lease(&World::Live, &main_app("release-1")).await;
        lease.unwrap_err();
        assert_eq!(fakes.platform.everything(), before);
        drop(
            fleet
                .lease(&World::Live, &main_app("release-1"))
                .await
                .unwrap(),
        );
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
            build(&fleet, "release-1", &app).await.unwrap();
            let before = platform.everything().len();
            fleet.faults.next(FleetCall::Lease, fault);
            let error = fleet.lease(&World::Live, &main_app("release-1")).await;
            let error = error.unwrap_err();
            let fits = match fault {
                FleetFault::Full => error == FleetError::Full,
                FleetFault::CannotStart => matches!(error, FleetError::CannotStart { .. }),
                FleetFault::StillStarting => error == FleetError::StillStarting,
                FleetFault::Lost | FleetFault::LostButDone => {
                    matches!(error, FleetError::Platform(PlatformError::Unknown { .. }))
                }
                // A crash has no answer at all. The suite plays it.
                FleetFault::Crash => false,
            };
            assert!(fits, "{fault:?}");
            assert_eq!(platform.everything().len() > before, happened, "{fault:?}");
            drop(
                fleet
                    .lease(&World::Live, &main_app("release-1"))
                    .await
                    .unwrap(),
            );
        }
    });
}

#[test]
fn many_threads_get_the_same_machine() {
    let Fakes { fleet, app, .. } = fakes();
    run(build(&fleet, "release-1", &app)).unwrap();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let fleet = fleet.clone();
            thread::spawn(move || {
                let lease = run(fleet.lease(&World::Live, &main_app("release-1"))).unwrap();
                lease.machine().clone()
            })
        })
        .collect();
    let mut machines: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    machines.dedup();
    assert_eq!(machines.len(), 1);
}

/// Nobody would know the point any more. Also when the row was stored after all: it must not name a
/// point that is gone.
#[test]
fn a_base_that_could_not_be_saved_leaves_no_point() {
    for fault in [LedgerFault::Fails, LedgerFault::FailsButDone] {
        run(async {
            let Fakes {
                fleet,
                platform,
                ledger,
                app,
                ..
            } = fakes();
            let nothing = platform.everything();
            let release = release("release-1");
            let school = fleet.capture_school(&release).await.unwrap();
            // The school belongs to the caller until the base is there.
            let before = platform.everything();
            ledger.faults.next(LedgerCall::Save, fault);
            let failed = fleet.build_base(&release, &app, &school).await;
            failed.unwrap_err();
            assert_eq!(platform.everything(), before, "{fault:?}");
            let built = fleet.build_base(&release, &app, &school).await;
            built.unwrap();
            let main = main_app("release-1");
            drop(fleet.lease(&World::Live, &main).await.unwrap());
            fleet.retire(&Retire::Release(release)).await.unwrap();
            assert_eq!(platform.everything(), nothing, "{fault:?}");
        });
    }
}

/// The point goes last, and it is forgotten only when it is gone.
#[test]
fn a_point_that_could_not_be_removed_is_removed_the_next_time() {
    run(async {
        let Fakes {
            fleet,
            platform,
            app,
            ..
        } = fakes();
        let before = platform.everything();
        let release = release("release-1");
        let parent = build(&fleet, "release-1", &app).await.unwrap();
        let build = NewBuild {
            version: version("steps"),
            parent,
            files: vec![],
        };
        fleet.publish(&build).await.unwrap();
        drop(fleet.lease(&World::Live, &shared("steps")).await.unwrap());
        for what in [Retire::Version(version("steps")), Retire::Release(release)] {
            let fault = PlatformFault::Lost;
            platform.faults.next(PlatformCall::RemovePoint, fault);
            fleet.retire(&what).await.unwrap_err();
            fleet.retire(&what).await.unwrap();
        }
        assert_eq!(platform.everything(), before);
    });
}

/// It failed, or somebody removed it past the fleet.
#[test]
fn a_replaced_machine_leaves_nothing_and_does_not_stop_others() {
    run(async {
        let Fakes {
            fleet,
            platform,
            app,
            ..
        } = fakes();
        build(&fleet, "release-1", &app).await.unwrap();
        let main = main_app("release-1");
        let lease = async || {
            let lease = fleet.lease(&World::Live, &main).await.unwrap();
            lease.machine().clone()
        };
        let first = lease().await;
        let count = platform.everything().len();
        platform.break_machine(&first).unwrap();
        let second = lease().await;
        assert_ne!(first, second);
        assert_eq!(platform.everything().len(), count);
        Machines::remove(&*platform, &second).await.unwrap();
        assert_eq!(fleet.put_idle_to_sleep().await, Ok(vec![]));
        let third = lease().await;
        assert_ne!(second, third);
        assert_eq!(platform.everything().len(), count);
    });
}

/// The bases are in the ledger. A new fleet, as after a restart, finds them there.
#[test]
fn a_restarted_fleet_knows_the_bases() {
    run(async {
        let fakes = fakes();
        let release = release("release-1");
        let school = fakes.fleet.capture_school(&release).await.unwrap();
        let base = fakes.fleet.build_base(&release, &fakes.app, &school);
        let base = base.await;
        let clock = Arc::new(FakeClock::new(school_time()));
        let ledger = Arc::new(fakes.ledger.open_again());
        let again = FakeFleet::new(fakes.platform.clone(), ledger, clock);
        let same = again.build_base(&release, &fakes.app, &school).await;
        assert_eq!(same, base);
        drop(
            again
                .lease(&World::Live, &main_app("release-1"))
                .await
                .unwrap(),
        );
    });
}

/// A base that does not start leaves nothing, so the owner can hand in the release again.
#[test]
fn a_broken_base_is_not_kept() {
    run(async {
        let Fakes {
            fleet, app, ledger, ..
        } = fakes();
        let broken = file("pages/home.php", BROKEN);
        let inside = Inside {
            files: [(broken.path, broken.content)].into(),
            ..Inside::default()
        };
        fleet.add_app(&app, Arc::new(PlainApp), inside).unwrap();
        let base = build(&fleet, "release-1", &app).await;
        assert!(matches!(base, Err(FleetError::CannotStart { .. })));
        assert_eq!(ledger.bases().await, Ok(vec![]));
    });
}

#[test]
fn a_test_world_starts_with_the_rows_of_its_point_and_a_closed_gate() {
    run(async {
        let Fakes {
            fleet,
            app,
            live,
            platform,
            ..
        } = fakes();
        let base = build(&fleet, "release-1", &app).await.unwrap();
        let database = fleet.capture_database().await.unwrap();
        let (ana, moves) = (person("pupil-1"), AccessChange::MoveTo(wish("steps")));
        let moved = live
            .change_access(&World::Live, &ana, &moves, school_time())
            .await;
        moved.unwrap();
        let copy = WorldCopy {
            beside: None,
            made_for: MadeFor::Check(version("steps")),
            app: base,
            serves: main_app("release-1"),
            database,
        };
        let made = fleet.copy_world(&copy).await.unwrap();
        let world = World::Test(made.id);
        // As in the product: until then, every question about this world is an error.
        live.gate(&world).await.unwrap_err();
        let connections = FakeConnections::new(platform, live.clone());
        connections.connect(&world, &made.database).await.unwrap();
        assert_eq!(live.gate(&world).await, Ok(Gate::Closed));
        assert_eq!(live.gate(&World::Live).await, Ok(Gate::Open));
        let access = live.access(&world, &ana).await.unwrap();
        assert_eq!(access, Some(PersonAccess::new_person()));
    });
}

/// The live database has moved on. A test school has not.
#[test]
fn a_test_school_has_the_rows_of_the_invented_school() {
    run(async {
        let Fakes {
            fleet,
            app,
            live,
            ledger,
            platform,
            ..
        } = fakes();
        let (ana, moves) = (person("pupil-1"), AccessChange::MoveTo(wish("steps")));
        let moved = live.change_access(&World::Live, &ana, &moves, school_time());
        moved.await.unwrap();
        let next = release("release-2");
        let app = build(&fleet, next.as_str(), &app).await.unwrap();
        let base = ledger.base(&next).await.unwrap().unwrap();
        let copy = WorldCopy {
            beside: None,
            made_for: MadeFor::Check(version("steps")),
            app,
            serves: main_app("release-2"),
            database: base.school,
        };
        let made = fleet.copy_world(&copy).await.unwrap();
        let world = World::Test(made.id);
        let connections = FakeConnections::new(platform, live.clone());
        connections.connect(&world, &made.database).await.unwrap();
        assert_eq!(live.live(&world).await.unwrap().release, next);
        let row = live.access(&world, &ana).await.unwrap();
        assert_eq!(row, Some(PersonAccess::new_person()));
    });
}

/// Whatever crashes, also a call that makes no machine, the next one of anybody works.
#[test]
fn a_crash_stops_nobody_else() {
    let calls = [
        FleetCall::BuildBase,
        FleetCall::Workspace,
        FleetCall::Publish,
        FleetCall::Lease,
        FleetCall::CopyWorld,
        FleetCall::FreeRoom,
        FleetCall::Retire,
    ];
    for call in calls {
        run(async {
            let Fakes { fleet, app, .. } = fakes();
            let base = build(&fleet, "release-1", &app).await.unwrap();
            let new = NewBuild {
                version: version("steps"),
                parent: base.clone(),
                files: vec![],
            };
            fleet.publish(&new).await.unwrap();
            let copy = WorldCopy {
                beside: None,
                made_for: MadeFor::Check(version("steps")),
                app: base.clone(),
                serves: shared("steps"),
                database: fleet.capture_database().await.unwrap(),
            };
            // So a lease that crashes makes no machine.
            drop(fleet.lease(&World::Live, &shared("steps")).await.unwrap());
            let crash = async {
                match call {
                    FleetCall::BuildBase => drop(build(&fleet, "release-1", &app).await),
                    FleetCall::Workspace => drop(fleet.workspace(&base).await),
                    FleetCall::Publish => drop(fleet.publish(&new).await),
                    FleetCall::Lease => drop(fleet.lease(&World::Live, &shared("steps")).await),
                    FleetCall::CopyWorld => drop(fleet.copy_world(&copy).await),
                    FleetCall::FreeRoom => drop(fleet.free_room().await),
                    FleetCall::Retire => {
                        let nothing = Retire::Machines(version("other"));
                        drop(fleet.retire(&nothing).await);
                    }
                }
            };
            fleet.faults.next(call, FleetFault::Crash);
            let mut context = Context::from_waker(Waker::noop());
            let mut crash = Box::pin(crash);
            assert!(crash.as_mut().poll(&mut context).is_pending(), "{call:?}");
            drop(crash);
            let main = main_app("release-1");
            let next = pin!(fleet.lease(&World::Live, &main)).poll(&mut context);
            assert!(matches!(next, Poll::Ready(Ok(_))), "{call:?}");
        });
    }
}
