//! The pass of a visit: for whom, for how long, and with which time.

use crate::stage::{ANA, Call, PASS_KEY, Stage, get, now, play, post};
use serde_json::json;
use std::sync::{Arc, Mutex};
use yours_access::verify;
use yours_core::formats::pass::Pass;
use yours_core::ports::live::LiveStore;
use yours_core::ports::platform::Machines;
use yours_core::ports::versions::{Observations, VisitError};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_testkit::build::{person, release, wish};
use yours_testkit::system::FakeClock;

fn read(pass: &str) -> Pass {
    let (key, pass) = (Secret::new(PASS_KEY), Secret::new(pass.to_owned()));
    verify(&key, &pass, &FakeClock::new(now())).unwrap()
}

#[test]
fn it_is_for_this_person_this_machine_and_its_version() {
    play(async {
        let stage = Stage::new().await;
        stage.visit(ANA, get("/")).await.unwrap();
        let pass = read(&stage.came()[0].pass());
        assert_eq!(pass.person, person(ANA));
        assert_eq!(pass.machine, stage.app);
        assert_eq!(pass.app_version, wish("steps"));
        assert_eq!(pass.release, release("release-1"));
        let world = World::Test(stage.world.clone());
        let access = stage.live.access(&world, &person(ANA)).await;
        assert_eq!(pass.epoch, access.unwrap().unwrap().epoch());
    });
}

/// Otherwise "this week" is another week every day. The pass itself lives in real time.
#[test]
fn the_app_is_told_the_time_of_test_worlds() {
    play(async {
        let stage = Stage::new().await;
        let told = Arc::new(Mutex::new(Vec::new()));
        let tells = told.clone();
        stage.on("/", move |call: Call| {
            let tells = tells.clone();
            async move {
                let me = call.get("/v1/me").await.1;
                tells.lock().unwrap().push(me["now"].clone());
                call.page("home")
            }
        });
        stage.visit(ANA, get("/")).await.unwrap();
        stage.clock.pass(3600);
        stage.visit(ANA, get("/")).await.unwrap();
        let fixed = json!("2026-12-23T12:00:00Z");
        assert_eq!(*told.lock().unwrap(), [fixed.clone(), fixed]);
    });
}

/// The app keeps the pass of its first page and tries it in the second one, and when nobody is there.
#[test]
fn each_visit_has_its_own_pass_and_it_ends_with_the_page() {
    play(async {
        let stage = Stage::new().await;
        stage.visit(ANA, get("/")).await.unwrap();
        let first = stage.came()[0].clone();
        assert_eq!(first.get("/v1/me").await.0, 403);
        let old = first.pass();
        stage.on("/second", move |call: Call| {
            let old = old.clone();
            async move {
                assert_eq!(call.get_with(Some(&old), "/v1/messages").await.0, 403);
                assert_eq!(call.get("/v1/me").await.0, 200);
                call.page("second")
            }
        });
        let second = stage.visit(ANA, get("/second")).await.unwrap();
        assert_eq!(second.operations.len(), 1);
        let came = stage.came();
        assert_ne!(came[0].pass(), came[1].pass());
        assert_ne!(read(&came[0].pass()).request, read(&came[1].pass()).request);
    });
}

/// Whoever asked for the visit gave up, or the app failed.
#[test]
fn the_pass_ends_with_a_visit_that_does_not_end_well() {
    play(async {
        let stage = Stage::new().await;
        stage.on("/hangs", async |_| std::future::pending().await);
        stage.on("/fails", async |_| {
            Err(yours_core::ports::guest::DialError::TooLarge)
        });
        let given_up = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            stage.visit(ANA, get("/hangs")),
        );
        given_up.await.unwrap_err();
        stage.visit(ANA, get("/fails")).await.unwrap_err();
        stage.visit(ANA, get("/hangs")).await.unwrap_err();
        let came = stage.came();
        assert_eq!(came.len(), 3);
        for call in came {
            assert_eq!(call.get("/v1/me").await.0, 403, "{}", call.request.path);
        }
    });
}

/// Nothing at all is sent there, not even a pass.
#[test]
fn only_the_app_of_a_test_world_is_ever_visited() {
    play(async {
        let stage = Stage::new().await;
        stage.visit(ANA, get("/")).await.unwrap();
        let unknown = yours_testkit::build::machine("machine-nobody-knows");
        for machine in [&stage.live_app, &stage.database, &unknown] {
            for request in [get("/"), post("/", "_form_id=x")] {
                let seen = stage.visits.visit(machine, &person(ANA), &request).await;
                assert_eq!(seen, Err(VisitError::NotATest), "{machine}");
            }
        }
        Machines::remove(&*stage.platform, &stage.app)
            .await
            .unwrap();
        let ledger = &stage.ledger;
        let row = yours_core::ports::ledger::Ledger::machine(&**ledger, &stage.app).await;
        let mut row = row.unwrap().unwrap();
        row.state = yours_core::machine::MachineState::Gone;
        let saved = yours_core::ports::ledger::Ledger::save_machine(&**ledger, &row).await;
        saved.unwrap();
        assert_eq!(stage.visit(ANA, get("/")).await, Err(VisitError::NotATest));
        assert_eq!(stage.came().len(), 1);
    });
}
