use super::*;
use yours_core::formats::release::ImageRef;
use yours_core::machine::MachineState;
use yours_core::operation::{Go, Moment, NoHook};
use yours_core::ports::fleet::MadeFor;
use yours_core::ports::platform::{Phase, PlatformError, Size, Tag, Which};
use yours_testkit::{
    build, guest,
    ledger::FakeLedger,
    platform::{FakePlatform, PlatformCall, PlatformFault, Server},
    system::{FakeClock, FakeIds},
};

struct Fixture {
    fleet: MachineFleet,
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    base: PointId,
    serves: Serves,
}

/// A point of a database. The machine that it was taken from is gone.
async fn school(platform: &FakePlatform, image: &ImageRef, id: &str) -> PointId {
    let tag = |step| Tag {
        operation: build::operation(id),
        step,
    };
    let network = Networks::create(platform, &tag(0)).await.unwrap();
    let size = Settings::default().app;
    let machine = Machines::create(platform, image, size, &network, &tag(1)).await;
    let machine = machine.unwrap();
    platform.arrived(&machine).await.unwrap();
    let point = platform.capture(&machine, &tag(2)).await.unwrap();
    platform.ready(&point).await.unwrap();
    let disk = platform.disk(&machine).unwrap();
    Machines::remove(platform, &machine).await.unwrap();
    Disks::remove(platform, &disk).await.unwrap();
    Networks::remove(platform, &network).await.unwrap();
    point
}

impl Fixture {
    async fn new() -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let image = ImageRef::new(format!("fixture@sha256:{}", "a".repeat(64))).unwrap();
        platform.add_image(&image, Arc::new(guest::PlainApp), guest::Inside::default());
        let outside = Outside {
            machines: platform.clone(),
            points: platform.clone(),
            disks: platform.clone(),
            networks: platform.clone(),
            capacity: platform.clone(),
            dialer: platform.clone(),
            workspace: platform.clone(),
            ledger: ledger.clone(),
            clock: Arc::new(FakeClock::new(build::school_time())),
            ids: Arc::new(FakeIds::default()),
            hook: Arc::new(NoHook),
        };
        let fleet = MachineFleet::new(outside, Settings::default());
        let school = school(&platform, &image, "school-1").await;
        let release = build::release("fixture");
        let base = fleet
            .build_base(&release, &AppSource::Image { reference: image }, &school)
            .await
            .unwrap();
        Self {
            fleet,
            platform,
            ledger,
            base,
            serves: Serves::Everyone { release },
        }
    }
}

fn run(test: impl std::future::Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(test);
}

#[test]
fn platform_failure_replaces_a_machine_at_once_with_an_open_lease() {
    run(async {
        let f = Fixture::new().await;
        let old = f.fleet.lease(&World::Live, &f.serves).await.unwrap();
        let machine = old.machine().clone();
        f.platform.break_machine(&machine).unwrap();
        let begin = tokio::time::Instant::now();
        let replacement = f.fleet.lease(&World::Live, &f.serves).await.unwrap();
        assert!(begin.elapsed() < f.fleet.settings().answer_within);
        assert_ne!(replacement.machine(), &machine);
        assert_eq!(
            f.platform.phase(replacement.machine()).await.unwrap(),
            Phase::Running
        );
        assert_eq!(
            f.ledger.machine(&machine).await.unwrap().unwrap().state,
            MachineState::Gone
        );
        // Both leases are deliberately still open at the assertions above.
        old.finish();
    });
}

#[test]
fn a_late_old_lease_cannot_release_the_replacement_lease() {
    for finished in [true, false] {
        run(async {
            let f = Fixture::new().await;
            let old = f.fleet.lease(&World::Live, &f.serves).await.unwrap();
            f.platform.break_machine(old.machine()).unwrap();
            let replacement = f.fleet.lease(&World::Live, &f.serves).await.unwrap();
            if finished {
                old.finish();
            } else {
                drop(old);
            }
            let fleet = f.fleet.clone();
            let mut retire = tokio::spawn(async move {
                fleet
                    .retire(&Retire::Release(build::release("fixture")))
                    .await
            });
            assert!(
                tokio::time::timeout(Duration::from_secs(1), &mut retire)
                    .await
                    .is_err()
            );
            assert_eq!(
                f.platform.phase(replacement.machine()).await.unwrap(),
                Phase::Running
            );
            replacement.finish();
            retire.await.unwrap().unwrap();
        });
    }
}

#[test]
fn an_unanswered_platform_call_is_not_a_failed_machine() {
    run(async {
        let f = Fixture::new().await;
        let old = f.fleet.lease(&World::Live, &f.serves).await.unwrap();
        let before = f.platform.everything();
        f.platform
            .faults
            .next(PlatformCall::Phase, PlatformFault::Lost);
        let answer = f.fleet.lease(&World::Live, &f.serves).await;
        assert!(matches!(
            answer,
            Err(FleetError::Platform(PlatformError::Unknown { .. }))
        ));
        assert_eq!(f.platform.faults.left(), 0);
        assert_eq!(f.platform.everything(), before);
        assert_eq!(
            f.ledger
                .machine(old.machine())
                .await
                .unwrap()
                .unwrap()
                .state,
            MachineState::Running
        );
        let again = f.fleet.lease(&World::Live, &f.serves).await.unwrap();
        assert_eq!(again.machine(), old.machine());
    });
}

#[test]
fn a_world_reserves_database_memory_before_starting_any_machine() {
    run(async {
        let f = Fixture::new().await;
        assert_eq!(f.fleet.settings().database.processors, 1);
        assert_eq!(f.fleet.settings().database.memory_bytes, 512 << 20);
        let database_builder = MachineFleet::new(
            f.fleet.inner.outside.clone(),
            Settings {
                app: Size {
                    processors: 1,
                    memory_bytes: 512 << 20,
                },
                ..Settings::default()
            },
        );
        let source = f
            .ledger
            .base(&build::release("fixture"))
            .await
            .unwrap()
            .unwrap()
            .app;
        let AppSource::Image { reference } = &source else {
            unreachable!("it is an image")
        };
        let school = school(&f.platform, reference, "school-2").await;
        let database = database_builder
            .build_base(&build::release("database"), &source, &school)
            .await
            .unwrap();
        let copy = WorldCopy {
            beside: None,
            made_for: MadeFor::Check(build::version("budget")),
            app: f.base,
            database,
            serves: f.serves,
        };
        // Two app-sized machines fit, but the 512 MiB database plus the app do not.
        f.platform.set_server(Server {
            total_bytes: 512 << 20,
            system_bytes: 0,
            ..Server::default()
        });
        let before = f.platform.everything();
        assert_eq!(f.fleet.copy_world(&copy).await, Err(FleetError::Full));
        assert_eq!(f.platform.everything(), before);
        f.platform.set_server(Server {
            total_bytes: 768 << 20,
            system_bytes: 0,
            ..Server::default()
        });
        let world = f.fleet.copy_world(&copy).await.unwrap();
        assert_eq!(f.platform.room().await.unwrap().declared_bytes, 768 << 20);
        f.fleet.retire(&Retire::World(world.id)).await.unwrap();
        assert_eq!(f.platform.everything(), before);
    });
}

#[test]
fn failed_test_machine_is_reported_without_replacing_its_world() {
    run(async {
        let f = Fixture::new().await;
        let world = f
            .fleet
            .copy_world(&WorldCopy {
                beside: None,
                made_for: MadeFor::Check(build::version("test")),
                app: f.base.clone(),
                database: f.base.clone(),
                serves: f.serves.clone(),
            })
            .await
            .unwrap();
        f.platform.break_machine(&world.app).unwrap();
        let before = f.platform.everything();
        let answer = f.fleet.lease(&World::Test(world.id), &f.serves).await;
        assert!(matches!(answer, Err(FleetError::CannotStart { .. })));
        assert_eq!(f.platform.everything(), before);
    });
}

#[test]
fn retiring_an_app_keeps_the_network_until_its_database_is_retired() {
    run(async {
        let f = Fixture::new().await;
        let version = build::version("test");
        let point = f
            .fleet
            .publish(&NewBuild {
                version: version.clone(),
                parent: f.base.clone(),
                files: vec![],
            })
            .await
            .unwrap();
        let world = f
            .fleet
            .copy_world(&WorldCopy {
                beside: None,
                made_for: MadeFor::Check(version.clone()),
                app: point,
                database: f.base,
                serves: Serves::Shared {
                    version: version.clone(),
                },
            })
            .await
            .unwrap();
        f.fleet.retire(&Retire::Machines(version)).await.unwrap();
        assert_eq!(
            f.platform.phase(&world.database).await.unwrap(),
            Phase::Running
        );
        assert_eq!(
            Networks::list(&*f.platform, &Which::AllOurs)
                .await
                .unwrap()
                .len(),
            1
        );
        f.fleet.retire(&Retire::World(world.id)).await.unwrap();
        assert!(
            Networks::list(&*f.platform, &Which::AllOurs)
                .await
                .unwrap()
                .is_empty()
        );
    });
}

/// Everybody who waited hears of it at once, and the next request begins again.
#[test]
fn a_panic_blocks_the_machine_for_nobody() {
    struct PanicsOnce(std::sync::atomic::AtomicBool);
    impl Hook for PanicsOnce {
        fn at(&self, _: &Moment<'_>) -> Go {
            let is_first = !self.0.swap(true, std::sync::atomic::Ordering::Relaxed);
            assert!(!is_first, "a planned panic");
            Go::On
        }
    }
    run(async {
        let f = Fixture::new().await;
        let outside = Outside {
            hook: Arc::new(PanicsOnce(false.into())),
            ..f.fleet.inner.outside.clone()
        };
        let fleet = MachineFleet::new(outside, Settings::default());
        let begin = tokio::time::Instant::now();
        let both = [(); 2].map(|()| {
            let (fleet, serves) = (fleet.clone(), f.serves.clone());
            tokio::spawn(async move { fleet.lease(&World::Live, &serves).await.err() })
        });
        for asked in both {
            let error = asked.await.unwrap();
            assert!(matches!(error, Some(FleetError::Ledger(_))), "{error:?}");
        }
        assert_eq!(tokio::time::Instant::now(), begin);
        drop(fleet.lease(&World::Live, &f.serves).await.unwrap());
    });
}
