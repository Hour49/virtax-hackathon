//! The way back of the live database, looked at in the middle.

use crate::outside::{Going, Seam};
use std::sync::Arc;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, PointId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::ports::connections::Connections;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Machines, Networks, Phase, PlatformError, Points, Tag};
use yours_core::serves::World;
use yours_testkit::build::{operation, school_time};
use yours_testkit::connections::{ConnectionsCall, ConnectionsFault, FakeConnections};
use yours_testkit::fleet::SIZE;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::places::{Hangs, Places};
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_testkit::system::FakeClock;
use yours_updates::copy::{LiveMachine, MachineParts};

struct Stage {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    connections: Arc<FakeConnections>,
    old: MachineRecord,
    point: PointId,
    database: LiveMachine,
}

fn tag(id: &str) -> Tag {
    let operation = operation(id);
    Tag { operation, step: 4 }
}

/// A live database, a point of it, and the program.
async fn stage(places: Places) -> Stage {
    let platform = Arc::new(FakePlatform::default());
    let ledger = Arc::new(FakeLedger::default());
    let image = ImageRef::new(format!("postgres@sha256:{}", "c".repeat(64))).unwrap();
    platform.add_image(&image, Arc::new(PlainApp), Inside::default());
    let made_by = tag("the-first-start");
    let network = Networks::create(&*platform, &made_by).await.unwrap();
    let id = Machines::create(&*platform, &image, SIZE, &network, &made_by);
    let id = id.await.unwrap();
    platform.arrived(&id).await.unwrap();
    let old = MachineRecord {
        disk: platform.disk(&id).unwrap(),
        id,
        world: World::Live,
        purpose: Purpose::Database,
        state: MachineState::Running,
        operation: made_by.operation,
        network,
        last_used: school_time(),
        sleeps: 0,
    };
    ledger.save_machine(&old).await.unwrap();
    let point = platform.capture(&old.id, &tag("the-switch")).await.unwrap();
    platform.ready(&point).await.unwrap();
    let connections = FakeConnections::new(platform.clone(), Arc::default());
    let connections = Arc::new(connections);
    connections.connect(&World::Live, &old.id).await.unwrap();
    let places = Arc::new(places);
    let seam = Arc::new(Seam {
        inner: platform.clone(),
        places,
    });
    let database = LiveMachine::new(MachineParts {
        ledger: ledger.clone(),
        machines: seam.clone(),
        points: seam.clone(),
        networks: seam.clone(),
        disks: seam,
        connections: connections.clone(),
        clock: Arc::new(FakeClock::new(school_time())),
    });
    Stage {
        platform,
        ledger,
        connections,
        old,
        point,
        database,
    }
}

impl Stage {
    fn phase(&self) -> Result<Phase, PlatformError> {
        run(self.platform.phase(&self.old.id))
    }

    fn has(&self, id: &str) -> bool {
        self.platform.everything().iter().any(|one| one == id)
    }
}

/// Without a point there is nothing to go back to, and the old machine has the only data.
#[test]
fn without_the_point_the_old_machine_stays() {
    let stage = run(stage(Places::default()));
    run(Points::remove(&*stage.platform, &stage.point)).unwrap();
    let back = run(stage.database.go_back(&stage.point, &tag("the-switch")));
    assert!(back.is_err());
    assert_eq!(stage.phase(), Ok(Phase::Running));
    assert_eq!(run(stage.database.machine()), Ok(stage.old.id.clone()));
}

/// There is not always room for both. The disk of the old one stays until the new one runs.
#[test]
fn the_old_machine_is_gone_before_the_new_one_starts() {
    let stage = run(stage(Places::hanging_at("start", Hangs::Before)));
    let id = tag("the-switch");
    let mut back = Going::new(stage.database.go_back(&stage.point, &id));
    assert!(back.go_on().is_none());
    assert_eq!(stage.phase(), Err(PlatformError::Gone));
    assert!(stage.has(stage.old.disk.as_str()));
    // And nobody takes it for the live one any more: it can't be reached.
    assert!(run(stage.database.machine()).is_err());
    let row = run(stage.ledger.machine(&stage.old.id)).unwrap().unwrap();
    assert_eq!(row.state, MachineState::Retiring);
}

/// The switch opens the gate after this, so "done" has to mean that saves reach the new one.
#[test]
fn a_way_back_without_a_connection_is_not_done() {
    let stage = run(stage(Places::default()));
    let (call, fault) = (ConnectionsCall::Connect, ConnectionsFault::Fails);
    stage.connections.faults.next(call, fault);
    let id = tag("the-switch");
    assert!(run(stage.database.go_back(&stage.point, &id)).is_err());
    assert_eq!(stage.connections.to(&World::Live), None);
    let new: MachineId = run(stage.database.machine()).unwrap();
    assert_ne!(new, stage.old.id);

    assert_eq!(run(stage.database.go_back(&stage.point, &id)), Ok(()));
    assert_eq!(stage.connections.to(&World::Live), Some(new.clone()));
    assert_eq!(run(stage.database.machine()), Ok(new));
    assert!(!stage.has(stage.old.disk.as_str()));
}

/// The first try has started a machine and could not connect it, so the way back is not over.
fn started_and_not_connected() -> (Stage, MachineId) {
    let stage = run(stage(Places::default()));
    let (call, fault) = (ConnectionsCall::Connect, ConnectionsFault::Fails);
    stage.connections.faults.next(call, fault);
    let back = run(stage.database.go_back(&stage.point, &tag("the-switch")));
    assert!(back.is_err());
    let new = run(stage.database.machine()).unwrap();
    (stage, new)
}

/// Nobody has used it: the doors are closed until the way back is over. Without another one, nobody ever gets in again.
#[test]
fn a_new_machine_that_ends_before_it_is_connected_is_replaced() {
    type Ends = fn(&Stage, &MachineId);
    let ways: [(&str, Ends); 2] = [
        ("its program ends", |stage, new| {
            stage.platform.break_machine(new).unwrap();
        }),
        ("it is gone", |stage, new| {
            run(Machines::remove(&*stage.platform, new)).unwrap();
        }),
    ];
    for (name, ends) in ways {
        let (stage, first) = started_and_not_connected();
        ends(&stage, &first);
        let back = run(stage.database.go_back(&stage.point, &tag("the-switch")));
        assert_eq!(back, Ok(()), "{name}");
        let new = run(stage.database.machine()).unwrap();
        assert_ne!(new, first, "{name}");
        assert_eq!(stage.connections.to(&World::Live), Some(new), "{name}");
        // Nothing is left of the first one: the point, and one machine with its disk and its network.
        let there = stage.platform.everything();
        assert_eq!(there.len(), 4, "{name}: {there:?}");
    }
}

/// Only a clear word of virtax counts. Otherwise a short trouble there would cost everybody one more start.
#[test]
fn a_new_machine_that_may_still_run_is_kept() {
    type Troubles = fn(&Stage, &MachineId);
    let troubles: [(&str, Troubles); 3] = [
        ("no answer", |stage, _| {
            let faults = &stage.platform.faults;
            faults.next(PlatformCall::Phase, PlatformFault::Lost);
        }),
        ("not now", |stage, _| {
            let faults = &stage.platform.faults;
            faults.next(PlatformCall::Phase, PlatformFault::NotNow);
        }),
        ("on its way", |stage, new| {
            stage.platform.never_sleeps(new).unwrap();
            assert!(run(stage.platform.sleep(new)).is_err());
            assert_eq!(run(stage.platform.phase(new)), Ok(Phase::Moving));
        }),
    ];
    for (name, trouble) in troubles {
        let (stage, new) = started_and_not_connected();
        trouble(&stage, &new);
        let back = run(stage.database.go_back(&stage.point, &tag("the-switch")));
        assert!(back.is_err(), "{name}");
        assert_eq!(run(stage.database.machine()), Ok(new), "{name}");
    }
}
