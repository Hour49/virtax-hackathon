//! The fake connections: the suite for the port, and the failure they can play.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, OperationId, TestWorldId};
use yours_core::ports::connections::Connections;
use yours_core::ports::live::StoreError;
use yours_core::ports::platform::{Machines, Networks, Tag};
use yours_core::serves::World;
use yours_testkit::build::release;
use yours_testkit::connections::{ConnectionsCall, ConnectionsFault, FakeConnections};
use yours_testkit::fleet::SIZE;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::suite::connections::{Outside, Setup};
use yours_testkit::{run, suite};

struct Fakes(Arc<FakeConnections>);

impl Outside for Fakes {
    fn leave_a_connection<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), StoreError> {
        self.0.leave_a_connection(machine);
        Box::pin(async { Ok(()) })
    }
    fn old_ones<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, usize, StoreError> {
        Box::pin(async { Ok(self.0.old_ones(machine)) })
    }
    fn none_of_ours<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            if self.0.has(machine) {
                let why = "a world has this machine".to_owned();
                return Err(StoreError::Failed { why });
            }
            Ok(())
        })
    }
}

async fn setup() -> (Setup, Arc<FakeConnections>) {
    let platform = Arc::new(FakePlatform::default());
    let live = Arc::new(FakeLive::default());
    let fake = Arc::new(FakeConnections::new(platform.clone(), live.clone()));
    let image = ImageRef::new(format!("postgres@sha256:{}", "c".repeat(64))).unwrap();
    platform.add_image(&image, Arc::new(PlainApp), Inside::default());
    let start = async |number: usize| {
        let operation = OperationId::new(format!("start-{number}")).unwrap();
        let tag = Tag { operation, step: 0 };
        let network = Networks::create(&*platform, &tag).await.unwrap();
        let machine = Machines::create(&*platform, &image, SIZE, &network, &tag);
        let machine = machine.await.unwrap();
        platform.arrived(&machine).await.unwrap();
        // A database without a world.
        let nowhere = World::Test(TestWorldId::new("nowhere").unwrap());
        let release = release(&format!("release-{number}"));
        live.add_world(nowhere.clone(), School::invented(), release);
        fake.add_database(machine.clone(), live.take_world(&nowhere).unwrap());
        machine
    };
    let setup = Setup {
        connections: fake.clone(),
        store: live.clone(),
        state: live.clone(),
        outside: Arc::new(Fakes(fake.clone())),
        machines: [start(1).await, start(2).await, start(3).await],
        empty: MachineId::new("no-such-machine").unwrap(),
    };
    (setup, fake)
}

#[test]
fn the_fake_passes_the_suite() {
    run(suite::connections::run(async || setup().await.0));
}

#[test]
fn a_planned_failure_leaves_the_world_without_a_database() {
    run(async {
        let (setup, fake) = setup().await;
        let [first, second, _] = &setup.machines;
        fake.connect(&World::Live, first).await.unwrap();
        fake.faults
            .next(ConnectionsCall::Connect, ConnectionsFault::Fails);
        fake.connect(&World::Live, second).await.unwrap_err();
        assert_eq!(fake.to(&World::Live), None);
        setup.state.live(&World::Live).await.unwrap_err();
        fake.connect(&World::Live, second).await.unwrap();
        assert_eq!(fake.to(&World::Live), Some(second.clone()));
        assert_eq!(fake.faults.left(), 0);
    });
}
