//! A way back of the live database that is not over yet, beside the regular tidying of the same program (`Tidying`, every
//! 60 seconds). The way back, the fleet and its recovery are the real ones, on one ledger and one virtax. Only those two
//! are fakes.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use yours_core::formats::release::ImageRef;
use yours_core::ids::PointId;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{NoHook, StepError};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Machines, Networks, Points, Tag};
use yours_core::serves::World;
use yours_fleet::machines::{MachineFleet, Outside, Settings};
use yours_fleet::recover::Recovery;
use yours_testkit::build::{operation, school_time};
use yours_testkit::connections::FakeConnections;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::system::{FakeClock, FakeIds};
use yours_updates::copy::{LiveMachine, MachineParts};

struct Stage {
    platform: Arc<FakePlatform>,
    database: Arc<LiveMachine>,
    recovery: Recovery,
    old: MachineRecord,
    point: PointId,
}

fn tag(id: &str) -> Tag {
    let operation = operation(id);
    Tag { operation, step: 8 }
}

impl Stage {
    /// The live database, and the point that a switch has taken of it.
    async fn new() -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(school_time()));
        let image = ImageRef::new(format!("postgres@sha256:{}", "c".repeat(64))).unwrap();
        platform.add_image(&image, Arc::new(PlainApp), Inside::default());
        let first = tag("the-first-start");
        let network = Networks::create(&*platform, &first).await.unwrap();
        let size = Settings::default().database;
        let id = Machines::create(&*platform, &image, size, &network, &first);
        let id = id.await.unwrap();
        platform.arrived(&id).await.unwrap();
        let old = MachineRecord {
            disk: platform.disk(&id).unwrap(),
            id,
            world: World::Live,
            purpose: Purpose::Database,
            state: MachineState::Running,
            operation: first.operation,
            network,
            last_used: school_time(),
            sleeps: 0,
        };
        ledger.save_machine(&old).await.unwrap();
        let point = platform.capture(&old.id, &tag("the-switch")).await.unwrap();
        platform.ready(&point).await.unwrap();
        let connections = FakeConnections::new(platform.clone(), Arc::default());
        connections.starts_with(World::Live, old.id.clone());
        let database = Arc::new(LiveMachine::new(MachineParts {
            ledger: ledger.clone(),
            machines: platform.clone(),
            points: platform.clone(),
            networks: platform.clone(),
            disks: platform.clone(),
            connections: Arc::new(connections),
            clock: clock.clone(),
        }));
        let outside = Outside {
            machines: platform.clone(),
            points: platform.clone(),
            networks: platform.clone(),
            disks: platform.clone(),
            capacity: platform.clone(),
            dialer: platform.clone(),
            workspace: platform.clone(),
            ledger,
            clock,
            ids: Arc::new(FakeIds::default()),
            hook: Arc::new(NoHook),
        };
        let fleet = MachineFleet::new(outside, Settings::default());
        Self {
            recovery: Recovery::new(fleet, database.clone()),
            platform,
            database,
            old,
            point,
        }
    }

    async fn goes_back(&self) -> Result<(), StepError> {
        let tag = tag("the-switch");
        self.database.go_back(&self.point, &tag).await
    }

    fn has_the_old_disk(&self) -> bool {
        let all = self.platform.everything();
        all.iter().any(|one| one == self.old.disk.as_str())
    }
}

/// "Its disk stays until the new one runs" (`LiveMachine`). The new one finds no room at first. The next try comes after a
/// pause, and the tidying in between.
#[tokio::test]
async fn the_old_disk_stays_while_the_way_back_is_not_over() {
    let stage = Stage::new().await;
    let no_room = PlatformFault::Full;
    stage.platform.faults.next(PlatformCall::Fork, no_room);
    assert!(stage.goes_back().await.is_err());
    assert!(stage.has_the_old_disk(), "the way back removed it");
    stage.recovery.pass().await;
    assert!(stage.has_the_old_disk(), "the tidying removed it");
}

/// virtax never starts a machine from this point. Then the old disk is the only place that still has what people saved.
#[tokio::test]
async fn the_old_disk_stays_if_no_machine_ever_starts_from_the_point() {
    let stage = Stage::new().await;
    for _ in 0..3 {
        let refused = PlatformFault::Refused;
        stage.platform.faults.next(PlatformCall::Fork, refused);
        assert!(stage.goes_back().await.is_err());
        assert!(stage.has_the_old_disk(), "the way back removed it");
    }
    stage.recovery.pass().await;
    let left = stage.platform.everything();
    assert!(stage.has_the_old_disk(), "all that is left: {left:?}");
}
