//! The first machine of the live database, with an end of the program at every place.

use crate::outside::{Going, Seam};
use crate::school_machine::Filler;
use std::sync::Arc;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, OperationId, ReleaseId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::Runner;
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{Disks, Machines, Networks, Phase, Tag, Which};
use yours_core::serves::World;
use yours_testkit::build::{operation, release, school_time};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::SIZE;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::places::Places;
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault, Strange};
use yours_testkit::run;
use yours_testkit::system::FakeClock;
use yours_updates::copy::{
    FirstFailed, FirstParts, LiveMachine, MachineParts, SchoolMachine, SchoolParts, first_database,
};

/// What stays when the program ends.
struct Stage {
    platform: Arc<FakePlatform>,
    ledger: Arc<FakeLedger>,
}

fn image() -> ImageRef {
    ImageRef::new(format!("postgres@sha256:{}", "c".repeat(64))).unwrap()
}

impl Stage {
    fn new() -> Self {
        let platform = Arc::new(FakePlatform::default());
        platform.add_image(&image(), Arc::new(PlainApp), Inside::default());
        let ledger = Arc::default();
        Self { platform, ledger }
    }

    /// One run of the command.
    fn program(&self, places: &Arc<Places>, fails: bool) -> FirstParts {
        let seam = Arc::new(Seam {
            inner: self.platform.clone(),
            places: places.clone(),
        });
        let filler = Filler::new(&self.platform, places, fails);
        let schools = SchoolMachine::new(SchoolParts {
            machines: seam.clone(),
            networks: seam.clone(),
            disks: seam.clone(),
            filler: Arc::new(filler),
            image: image(),
            size: SIZE,
        });
        FirstParts {
            runner: Arc::new(Runner::new(self.ledger.clone(), places.clone())),
            ledger: self.ledger.clone(),
            schools: Arc::new(schools),
            disks: seam.clone(),
            networks: seam,
            clock: Arc::new(FakeClock::new(school_time())),
        }
    }

    fn makes(&self, id: &str) -> Result<MachineId, FirstFailed> {
        let program = self.program(&Arc::default(), false);
        run(first_database(&program, &the_release(), &operation(id)))
    }

    /// It is the only machine, it runs, and everybody finds it.
    fn check(&self, machine: &MachineId) {
        let all = run(Machines::list(&*self.platform, &Which::AllOurs)).unwrap();
        assert_eq!(all.len(), 1, "a second machine");
        assert_eq!(self.platform.everything().len(), 3);
        assert_eq!(run(self.platform.phase(machine)), Ok(Phase::Running));
        let live = LiveMachine::new(MachineParts {
            ledger: self.ledger.clone(),
            machines: self.platform.clone(),
            points: self.platform.clone(),
            networks: self.platform.clone(),
            disks: self.platform.clone(),
            connections: Arc::new(FakeConnections::new(self.platform.clone(), Arc::default())),
            clock: Arc::new(FakeClock::new(school_time())),
        });
        assert_eq!(run(live.machine()), Ok(machine.clone()));
        let rows = run(self.ledger.machines()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].disk, self.platform.disk(machine).unwrap());
        assert_eq!(rows[0].network, self.platform.network(machine).unwrap());
        assert_eq!(run(self.ledger.open_operations()), Ok(vec![]));
    }
}

fn the_release() -> ReleaseId {
    release("release-1")
}

#[test]
fn it_makes_one_and_refuses_a_second() {
    let stage = Stage::new();
    let machine = stage.makes("first").unwrap();
    stage.check(&machine);
    let refused = stage.makes("second");
    let there = machine.clone();
    assert_eq!(refused, Err(FirstFailed::AlreadyThere { machine: there }));
    stage.check(&machine);
}

/// During a way back, the old one is on its way out and the new one is not there yet.
#[test]
fn a_live_database_in_any_state_is_enough_to_refuse() {
    for state in [
        MachineState::Starting,
        MachineState::Retiring,
        MachineState::Unknown,
    ] {
        let stage = Stage::new();
        let machine = stage.makes("first").unwrap();
        let row = run(stage.ledger.machine(&machine)).unwrap().unwrap();
        let other = MachineRecord { state, ..row };
        run(stage.ledger.save_machine(&other)).unwrap();
        let refused = stage.makes("second");
        assert_eq!(refused, Err(FirstFailed::AlreadyThere { machine }));
        assert_eq!(stage.platform.everything().len(), 3);
    }
}

/// Only the live database counts, not the one of a test world.
#[test]
fn the_database_of_a_test_world_is_no_reason_to_refuse() {
    let stage = Stage::new();
    let row = MachineRecord {
        id: MachineId::new("a-copy").unwrap(),
        world: World::Test(yours_core::ids::TestWorldId::new("test-1").unwrap()),
        purpose: Purpose::Database,
        state: MachineState::Running,
        operation: operation("another"),
        disk: yours_core::ids::DiskId::new("disk").unwrap(),
        network: yours_core::ids::NetworkId::new("network").unwrap(),
        last_used: school_time(),
        sleeps: 0,
    };
    run(stage.ledger.save_machine(&row)).unwrap();
    // Its disk and its network are not taken for ours.
    let platform = &*stage.platform;
    let tag = Tag {
        operation: operation("another"),
        step: 0,
    };
    run(Disks::create(platform, 1 << 30, &tag)).unwrap();
    run(Networks::create(platform, &tag)).unwrap();
    let machine = stage.makes("first").unwrap();
    let row = run(stage.ledger.machine(&machine)).unwrap().unwrap();
    assert_eq!(Ok(row.disk), platform.disk(&machine));
    assert_eq!(Ok(row.network), platform.network(&machine));
}

/// virtax made it twice. Nobody would know the second one, so both go.
#[test]
fn two_machines_from_one_call_are_never_the_live_database() {
    let stage = Stage::new();
    let strange = &stage.platform.strange;
    strange.next(PlatformCall::CreateMachine, Strange::Twice);
    let made = stage.makes("first");
    assert!(matches!(made, Err(FirstFailed::NotMade { .. })), "{made:?}");
    assert!(stage.platform.everything().is_empty());
    stage.check(&stage.makes("second").unwrap());
}

#[test]
fn cut_off_at_any_place_it_can_be_called_again_and_there_is_one() {
    let mut finished = 0;
    for place in 1.. {
        let stage = Stage::new();
        let places = Arc::new(Places::ending_at(place));
        let program = stage.program(&places, false);
        let (release, id) = (the_release(), operation("first"));
        drop(Going::new(first_database(&program, &release, &id)).go_on());
        if places.passed() < place {
            break;
        }
        // The second one ends early too, at every place.
        for second in 1.. {
            let places = Arc::new(Places::ending_at(second));
            let program = stage.program(&places, false);
            let id = operation(&format!("again-{second}"));
            drop(Going::new(first_database(&program, &release, &id)).go_on());
            if places.passed() < second {
                break;
            }
        }
        let machine = match stage.makes("last") {
            Ok(machine) => machine,
            // The one before had only not said so.
            Err(FirstFailed::AlreadyThere { machine }) => {
                finished += 1;
                machine
            }
            other => panic!("place {place}: {other:?}"),
        };
        stage.check(&machine);
    }
    assert!(finished > 0);
}

/// An empty database would look like a school without people.
#[test]
fn one_that_was_not_filled_is_never_written_down() {
    let stage = Stage::new();
    let program = stage.program(&Arc::default(), true);
    let made = run(first_database(&program, &the_release(), &operation("one")));
    assert!(matches!(&made, Err(FirstFailed::NotMade { why }) if why.contains("does not answer")));
    assert_eq!(run(stage.ledger.machines()), Ok(vec![]));
    assert!(stage.platform.everything().is_empty());
    stage.check(&stage.makes("two").unwrap());
}

#[test]
fn a_failure_leaves_nothing_or_can_be_repeated() {
    let again = |stage: &Stage, name: &str| {
        let made = (0..4).find_map(|number| {
            let id = OperationId::new(format!("again-{number}")).unwrap();
            match stage.makes(id.as_str()) {
                Ok(machine) | Err(FirstFailed::AlreadyThere { machine }) => Some(machine),
                Err(_) => None,
            }
        });
        stage.check(&made.unwrap_or_else(|| panic!("{name}")));
    };
    for call in [
        PlatformCall::CreateNetwork,
        PlatformCall::CreateMachine,
        PlatformCall::Arrived,
        PlatformCall::ListDisks,
        PlatformCall::ListNetworks,
        PlatformCall::RemoveMachine,
    ] {
        for fault in [PlatformFault::NotNow, PlatformFault::LostButDone] {
            let stage = Stage::new();
            stage.platform.faults.next(call, fault);
            let first = stage.makes("first");
            // One failure is cleared up in the same call.
            let is_over = !matches!(first, Err(FirstFailed::NotOver { .. }));
            assert!(is_over, "{call:?} {fault:?}: {first:?}");
            again(&stage, &format!("{call:?} {fault:?}"));
        }
    }
    for call in [LedgerCall::Save, LedgerCall::Read] {
        for fault in [LedgerFault::Fails, LedgerFault::FailsButDone] {
            let stage = Stage::new();
            stage.ledger.faults.next(call, fault);
            let _ = stage.makes("first");
            again(&stage, &format!("{call:?} {fault:?}"));
        }
    }
}
