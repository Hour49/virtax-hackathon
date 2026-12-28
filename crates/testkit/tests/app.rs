//! The fake of an app package's data: the suite of its port.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use yours_core::ids::TestWorldId;
use yours_core::serves::World;
use yours_testkit::build::release;
use yours_testkit::live::FakeLive;
use yours_testkit::{club, run, suite};

fn setup() -> suite::app::Setup {
    let test_world = World::Test(TestWorldId::new("test-1").unwrap());
    let fake = FakeLive::default();
    for world in [World::Live, test_world.clone()] {
        fake.add_app(
            world,
            club::contracts(),
            &club::data(),
            release("release-1"),
        );
    }
    let fake = Arc::new(fake);
    suite::app::Setup {
        app: fake.clone(),
        live: fake.clone(),
        state: fake.clone(),
        names: fake,
        test_world,
    }
}

#[test]
fn the_fake_passes_the_suite() {
    run(suite::app::run(async || setup()));
}

#[test]
fn the_fake_passes_the_suite_of_the_next_contract() {
    run(suite::app_next::run(async || setup()));
}
