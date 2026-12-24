//! `Observations` on the real access check and the real data endpoint. virtax, the ledger and the
//! database are the fakes. No sockets and no real time.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod errors;
mod forms;
mod operations;
mod passes;
mod stage;

use stage::{ANA, Stage, get, play};
use std::sync::Arc;
use yours_testkit::suite::observations::{self, Setup};

/// The same suite as the fake.
#[test]
fn the_visits_pass_the_suite() {
    play(observations::run(async || {
        let stage = Stage::new().await;
        stage.on("/", async |call| {
            call.get("/v1/me").await;
            call.get("/v1/assignments").await;
            call.page("home")
        });
        stage.has_record(&stage.world, ANA, true).await;
        stage.has_record(&stage.other_world, ANA, false).await;
        Setup {
            observations: Arc::clone(&stage.visits) as _,
            world: stage.world.clone(),
            other_world: stage.other_world.clone(),
            machine: stage.app.clone(),
            live: stage.live_app.clone(),
            request: get("/"),
        }
    }));
}
