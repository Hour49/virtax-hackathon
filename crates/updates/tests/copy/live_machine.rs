//! The way back: another machine takes the place of the live database.

use crate::outside::{Going, Seam};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, PointId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::StepError;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Machines, Networks, Phase, PlatformError, Points, Tag};
use yours_core::serves::World;
use yours_testkit::build::{operation, school_time};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::SIZE;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::places::Places;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_testkit::system::FakeClock;
use yours_updates::copy::{LiveMachine, MachineParts};

struct Stage {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
    old: MachineId,
    point: PointId,
    /// What is there besides the machine, its disk and its network.
    others: usize,
}

struct Program {
    database: LiveMachine,
    connections: Arc<FakeConnections>,
    places: Arc<Places>,
}

fn tag(id: &str) -> Tag {
    Tag {
        operation: operation(id),
        step: 4,
    }
}

impl Stage {
    fn new() -> Self {
        run(Self::build())
    }

    async fn build() -> Self {
        let platform = Arc::new(FakePlatform::default());
        let ledger = Arc::new(FakeLedger::default());
        let image = ImageRef::new(format!("postgres@sha256:{}", "c".repeat(64))).unwrap();
        platform.add_image(&image, Arc::new(PlainApp), Inside::default());
        let made_by = tag("the-first-start");
        let network = Networks::create(&*platform, &made_by).await.unwrap();
        let old = Machines::create(&*platform, &image, SIZE, &network, &made_by);
        let old = old.await.unwrap();
        platform.arrived(&old).await.unwrap();
        let row = MachineRecord {
            id: old.clone(),
            world: World::Live,
            purpose: Purpose::Database,
            state: MachineState::Running,
            operation: made_by.operation,
            disk: platform.disk(&old).unwrap(),
            network,
            last_used: school_time(),
            sleeps: 0,
        };
        ledger.save_machine(&row).await.unwrap();
        let others = platform.everything().len() - 3;
        assert_eq!(others, 0);
        let point = platform.capture(&old, &tag("the-switch")).await.unwrap();
        platform.ready(&point).await.unwrap();
        Self {
            platform,
            ledger,
            old,
            point,
            others: 1,
        }
    }

    fn start(&self, places: Places) -> Program {
        let places = Arc::new(places);
        let connections = FakeConnections::new(self.platform.clone(), Arc::default());
        let connections = Arc::new(connections);
        let platform = Arc::new(Seam {
            inner: self.platform.clone(),
            places: places.clone(),
        });
        let database = LiveMachine::new(MachineParts {
            ledger: self.ledger.clone(),
            machines: platform.clone(),
            points: platform.clone(),
            networks: platform.clone(),
            disks: platform,
            connections: Arc::new(Seam {
                inner: connections.clone(),
                places: places.clone(),
            }),
            clock: Arc::new(FakeClock::new(school_time())),
        });
        let now = run(database.machine());
        // As `control` does it at every start.
        if let Ok(now) = now {
            let is_there = run(self.platform.phase(&now)) == Ok(Phase::Running);
            if is_there {
                connections.starts_with(World::Live, now);
            }
        }
        Program {
            database,
            connections,
            places,
        }
    }

    fn rows(&self) -> Vec<MachineRecord> {
        let rows = run(self.ledger.machines()).unwrap().into_iter();
        rows.filter(|row| row.state != MachineState::Gone).collect()
    }

    /// One machine, one row, one connection, and nothing of the old one.
    fn check(&self, program: &Program) {
        let now = run(program.database.machine()).unwrap();
        assert_ne!(now, self.old);
        assert_eq!(run(self.platform.phase(&now)), Ok(Phase::Running));
        assert_eq!(
            run(self.platform.phase(&self.old)),
            Err(PlatformError::Gone)
        );
        assert_eq!(program.connections.to(&World::Live), Some(now.clone()));
        let rows = self.rows();
        assert_eq!(rows.len(), 1, "{rows:?}");
        let row = &rows[0];
        assert_eq!((&row.id, &row.world), (&now, &World::Live));
        assert_eq!(
            (&row.purpose, row.state),
            (&Purpose::Database, MachineState::Running)
        );
        assert_eq!(row.disk, self.platform.disk(&now).unwrap());
        assert_eq!(row.network, self.platform.network(&now).unwrap());
        // The regular cleanup asks which operation made it.
        assert_eq!(row.operation, operation("the-switch"));
        let there: BTreeSet<_> = self.platform.everything().into_iter().collect();
        assert_eq!(there.len(), 3 + self.others, "{there:?}");
        assert!(
            there.contains(self.point.as_str()),
            "the switch removes the point itself"
        );
    }
}

fn go_back(stage: &Stage, program: &Program) -> Result<(), StepError> {
    run(program.database.go_back(&stage.point, &tag("the-switch")))
}

#[test]
fn a_new_machine_takes_the_place_of_the_old_one() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    assert_eq!(run(program.database.machine()), Ok(stage.old.clone()));
    assert_eq!(go_back(&stage, &program), Ok(()));
    stage.check(&program);
    // The next program finds it too.
    let program = stage.start(Places::default());
    stage.check(&program);
}

/// Between the two, nobody has a database. A save to the old one would be lost.
#[test]
fn the_old_one_is_out_of_reach_before_the_new_one_starts() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    go_back(&stage, &program).unwrap();
    let calls = program.places.calls();
    let place = |name: &str| calls.iter().position(|call| call == name).unwrap();
    let last = calls.iter().rposition(|call| call == "connect").unwrap();
    assert!(place("disconnect") < place("start"), "{calls:?}");
    assert!(
        place("start") < last && place("arrived") < last,
        "{calls:?}"
    );
}

#[test]
fn an_end_at_any_place_can_be_finished() {
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.start(Places::ending_at(place));
        let (id, point) = (tag("the-switch"), stage.point.clone());
        drop(Going::new(program.database.go_back(&point, &id)).go_on());
        if program.places.passed() < place {
            break;
        }
        for second in (1..).step_by(2) {
            let program = stage.start(Places::ending_at(second));
            drop(Going::new(program.database.go_back(&point, &id)).go_on());
            if program.places.passed() < second {
                break;
            }
        }
        let program = stage.start(Places::default());
        assert_eq!(go_back(&stage, &program), Ok(()), "place {place}");
        stage.check(&program);
    }
}

#[test]
fn a_failure_can_be_repeated() {
    let calls = [
        PlatformCall::CreateNetwork,
        PlatformCall::CopyBootDisk,
        PlatformCall::Fork,
        PlatformCall::Arrived,
        PlatformCall::RemoveMachine,
        PlatformCall::RemoveDisk,
        PlatformCall::RemoveNetwork,
        PlatformCall::ListMachines,
    ];
    for call in calls {
        for fault in [
            PlatformFault::NotNow,
            PlatformFault::Lost,
            PlatformFault::LostButDone,
        ] {
            let stage = Stage::new();
            stage.platform.faults.next(call, fault);
            again_until_done(&stage, &format!("{call:?} {fault:?}"));
        }
    }
    for call in [LedgerCall::Save, LedgerCall::Read] {
        for fault in [LedgerFault::Fails, LedgerFault::FailsButDone] {
            let stage = Stage::new();
            let program = stage.start(Places::default());
            stage.ledger.faults.next(call, fault);
            let _ = go_back(&stage, &program);
            again_until_done(&stage, &format!("{call:?} {fault:?}"));
        }
    }
}

fn again_until_done(stage: &Stage, name: &str) {
    let program = stage.start(Places::default());
    let done = (0..4).any(|_| go_back(stage, &program).is_ok());
    assert!(done, "{name}");
    stage.check(&program);
}

/// Somebody gave the first one up by hand, so nobody goes on with it. The regular tidying never touches the live
/// database, so its old disk is still there.
#[test]
fn the_next_way_back_clears_up_after_one_that_nobody_finished() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let (call, fault) = (PlatformCall::Fork, PlatformFault::Refused);
    stage.platform.faults.next(call, fault);
    assert!(go_back(&stage, &program).is_err());
    let old = stage.rows();
    assert_eq!((old.len(), old[0].state), (1, MachineState::Retiring));
    let next = tag("the-next-switch");
    assert_eq!(run(program.database.go_back(&stage.point, &next)), Ok(()));
    let rows = stage.rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(run(program.database.machine()), Ok(rows[0].id.clone()));
    let there = stage.platform.everything();
    let old_disk = old[0].disk.as_str();
    assert!(!there.iter().any(|one| one == old_disk), "{there:?}");
}

/// Without a clear answer from the ledger, nobody may guess which machine is the live one.
#[test]
fn no_machine_or_two_is_an_error() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let row = stage.rows().remove(0);
    let second = MachineRecord {
        id: MachineId::new("another").unwrap(),
        ..row.clone()
    };
    run(stage.ledger.save_machine(&second)).unwrap();
    assert!(run(program.database.machine()).is_err());
    // One that is on its way out doesn't count.
    let state = MachineState::Retiring;
    let retiring = MachineRecord {
        state,
        ..second.clone()
    };
    run(stage.ledger.save_machine(&retiring)).unwrap();
    assert_eq!(run(program.database.machine()), Ok(row.id.clone()));
    for row in [row, second] {
        let state = MachineState::Gone;
        run(stage.ledger.save_machine(&MachineRecord { state, ..row })).unwrap();
    }
    assert!(run(program.database.machine()).is_err());
}

/// Which machine it is follows from the ledger, also after a way back.
#[test]
fn it_stands_still_and_goes_on() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let still = |machine: &MachineId| stage.platform.stands_still(machine).unwrap();
    // The way back calls it when the machine never stood still too.
    assert_eq!(run(program.database.go_on()), Ok(()));
    assert_eq!(run(program.database.stand_still()), Ok(()));
    assert!(still(&stage.old));
    // The next program finds it like that.
    let program = stage.start(Places::default());
    assert_eq!(run(program.database.go_on()), Ok(()));
    assert!(!still(&stage.old));

    go_back(&stage, &program).unwrap();
    let new = run(program.database.machine()).unwrap();
    assert_eq!(run(program.database.stand_still()), Ok(()));
    assert!(still(&new));
    assert_eq!(run(program.database.go_on()), Ok(()));
    stage.check(&program);
}

/// Without a clear answer from the ledger, it stops nobody's machine.
#[test]
fn without_a_live_database_nothing_stands_still() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    let row = stage.rows().remove(0);
    let state = MachineState::Retiring;
    run(stage.ledger.save_machine(&MachineRecord { state, ..row })).unwrap();
    let refused = run(program.database.machine()).unwrap_err();
    assert_eq!(run(program.database.stand_still()), Err(refused.clone()));
    assert_eq!(run(program.database.go_on()), Err(refused));
    assert!(!stage.platform.stands_still(&stage.old).unwrap());
}
