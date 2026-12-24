//! The suite for `Observations`.

use super::cases;
use crate::build::{extra, person};
use serde_json::json;
use std::sync::Arc;
use yours_core::ids::{MachineId, TestWorldId};
use yours_core::ports::guest::PageRequest;
use yours_core::ports::versions::{Observations, VisitError};

/// What the real side tests by itself, in `apps/control/tests/visits`.
pub const NOT_PROVEN: [&str; 4] = [
    "operations of two visits at the same moment are not mixed up",
    "an operation that was refused is listed too, and the page cannot hide one",
    "forms and headers follow the rules of the router",
    "a failure of ours is an error, and never a page",
];

pub struct Setup {
    pub observations: Arc<dyn Observations>,
    pub world: TestWorldId,
    /// Another one. Here the same record is `{"done":false}`.
    pub other_world: TestWorldId,
    /// The app of this world.
    pub machine: MachineId,
    /// A machine of the live world.
    pub live: MachineId,
    /// `pupil-1` opens a page with it that asks for data at least twice.
    pub request: PageRequest,
}

/// Runs every case. In the world, `pupil-1` has the small record `family-steps/a` with
/// `{"done":true}`.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        a_visit_shows_the_page_and_the_same_operations_again
        a_live_machine_is_never_visited
        records_belong_to_one_person_and_world
    }
}

async fn a_visit_shows_the_page_and_the_same_operations_again(setup: Setup) {
    let ana = person("pupil-1");
    let visit = async || {
        let visit = setup
            .observations
            .visit(&setup.machine, &ana, &setup.request);
        visit.await.unwrap()
    };
    let first = visit().await;
    assert_eq!(first.page.status, 200);
    assert!(first.operations.len() >= 2);
    assert_eq!(
        visit().await.operations,
        first.operations,
        "in the same order"
    );
}

async fn a_live_machine_is_never_visited(setup: Setup) {
    let ana = person("pupil-1");
    let visit = setup.observations.visit(&setup.live, &ana, &setup.request);
    assert_eq!(visit.await, Err(VisitError::NotATest));
}

async fn records_belong_to_one_person_and_world(setup: Setup) {
    let read = async |world: &TestWorldId, name: &str, family: &str| {
        let (person, record) = (person(name), extra(family, "a"));
        setup.observations.record(world, &person, &record).await
    };
    let done = Ok(Some(json!({ "done": true })));
    assert_eq!(read(&setup.world, "pupil-1", "family-steps").await, done);
    assert_eq!(
        read(&setup.world, "pupil-2", "family-steps").await,
        Ok(None)
    );
    assert_eq!(read(&setup.world, "pupil-1", "another").await, Ok(None));
    let not_done = Ok(Some(json!({ "done": false })));
    let other = read(&setup.other_world, "pupil-1", "family-steps").await;
    assert_eq!(other, not_done);
    assert_eq!(read(&setup.world, "pupil-1", "family-steps").await, done);
}
