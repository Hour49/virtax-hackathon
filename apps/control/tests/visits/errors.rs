//! "Nothing was sent", "we don't know" and "it was not the version's fault" are never mixed up.

use crate::stage::{ANA, BEN, Call, Stage, get, page, play, post};
use serde_json::json;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::time::Instant;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::{AccessChange, LiveStore, ReleaseState, StoreError};
use yours_core::ports::platform::Machines;
use yours_core::ports::versions::{Observation, Observations, VisitError};
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::person;
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};

fn is_unknown(seen: &Result<Observation, VisitError>) -> bool {
    matches!(seen, Err(VisitError::Dial(DialError::NoAnswer { .. })))
}

fn is_store(seen: &Result<Observation, VisitError>) -> bool {
    matches!(seen, Err(VisitError::Store(_)))
}

#[test]
fn each_error_of_the_dialer_arrives_as_it_is() {
    for error in [
        DialError::NotReached { why: "a".into() },
        DialError::NoAnswer { why: "b".into() },
        DialError::TooLarge,
    ] {
        play(async {
            let stage = Stage::new().await;
            let says = error.clone();
            stage.on("/", move |_| {
                let says = says.clone();
                async move { Err(says) }
            });
            let seen = stage.visit(ANA, get("/")).await;
            assert_eq!(seen, Err(VisitError::Dial(error.clone())));
            assert_eq!(stage.came().len(), 1, "it was sent again");
        });
    }
}

/// `expect_status` can ask for it.
#[test]
fn an_error_of_the_app_is_a_page() {
    for status in [404, 500, 503] {
        play(async {
            let stage = Stage::new().await;
            stage.on("/", move |_| async move { page(status, &[], "sorry") });
            let page = stage.visit(ANA, get("/")).await.unwrap().page;
            assert_eq!((page.status, page.body), (status, b"sorry".to_vec()));
        });
    }
}

#[test]
fn a_machine_that_sleeps_was_not_reached() {
    play(async {
        let stage = Stage::new().await;
        Machines::sleep(&*stage.platform, &stage.app).await.unwrap();
        let seen = stage.visit(ANA, get("/")).await;
        let nothing = matches!(seen, Err(VisitError::Dial(DialError::NotReached { .. })));
        assert!(nothing, "{seen:?}");
    });
}

#[test]
fn an_app_that_takes_too_long_gives_no_answer() {
    play(async {
        let stage = Stage::with(|settings| {
            assert_eq!(settings.answer_time, Duration::from_secs(30));
            settings.answer_time = Duration::from_secs(7);
        });
        let stage = stage.await;
        stage.on("/", async |_| std::future::pending().await);
        let begun = Instant::now();
        let seen = stage.visit(ANA, get("/")).await;
        assert!(is_unknown(&seen), "{seen:?}");
        assert_eq!(begun.elapsed().as_secs(), 7);
    });
}

#[test]
fn a_page_over_the_limit_is_too_large() {
    play(async {
        let stage = Stage::with(|settings| settings.answer_bytes = 10).await;
        stage.on("/ten", async |_| page(200, &[], "0123456789"));
        stage.on("/more", async |_| page(200, &[], "0123456789a"));
        assert!(stage.visit(ANA, get("/ten")).await.is_ok());
        let seen = stage.visit(ANA, get("/more")).await;
        assert_eq!(seen, Err(VisitError::Dial(DialError::TooLarge)));
    });
}

async fn saves(stage: &Stage) -> Result<Observation, VisitError> {
    stage.on("/save", async |call: Call| {
        call.put("a", json!(1)).await;
        call.page("saved!")
    });
    let form = stage.form(ANA).await;
    let request = post("/save", &format!("_form_id={form}"));
    stage.visit(ANA, request).await
}

/// The app says "saved" and cannot know it.
#[test]
fn a_save_without_a_certain_answer_is_unknown() {
    for fault in [LiveFault::Lost, LiveFault::LostButDone] {
        play(async {
            let stage = Stage::new().await;
            stage.live.faults.next(LiveCall::Save, fault);
            let seen = saves(&stage).await;
            assert!(is_unknown(&seen), "{seen:?}");
        });
    }
    play(async {
        let stage = Stage::new().await;
        stage.slow.holds.store(true, Ordering::SeqCst);
        stage.on("/leaves", async |call: Call| {
            let later = call.clone();
            tokio::spawn(async move { later.put("a", json!(1)).await });
            crate::stage::settle().await;
            call.page("saved!")
        });
        let form = stage.form(ANA).await;
        let request = post("/leaves", &format!("_form_id={form}"));
        let seen = stage.visit(ANA, request).await;
        assert!(is_unknown(&seen), "{seen:?}");
    });
}

/// Otherwise a short failure of ours would throw a good version away.
#[test]
fn a_failure_of_ours_during_the_visit_is_not_a_page() {
    play(async {
        let stage = Stage::new().await;
        stage.on("/", async |call: Call| {
            assert_eq!(call.get("/v1/me").await.0, 403);
            call.page("something is wrong")
        });
        stage.live.faults.next(LiveCall::Read, LiveFault::Fails);
        let seen = stage.visit(ANA, get("/")).await;
        assert!(is_store(&seen), "{seen:?}");

        stage.live.faults.next(LiveCall::Save, LiveFault::Fails);
        let seen = saves(&stage).await;
        assert!(is_store(&seen), "{seen:?}");
        // The next one is fine again.
        assert!(saves(&stage).await.unwrap().operations[0].allowed);
    });
}

/// Whoever made the world forgot to open it.
#[test]
fn a_closed_gate_of_the_test_world_is_an_error() {
    play(async {
        let stage = Stage::new().await;
        let world = World::Test(stage.world.clone());
        stage.live.close_gate(&world).await.unwrap();
        let seen = saves(&stage).await;
        assert!(is_store(&seen), "{seen:?}");
        stage.live.open_gate(&world).await.unwrap();
        assert!(saves(&stage).await.is_ok());
    });
}

#[test]
fn what_fails_before_the_visit_is_an_error_and_nothing_is_sent() {
    play(async {
        let stage = Stage::new().await;
        for fault in [LedgerFault::Fails, LedgerFault::Damaged] {
            stage.ledger.faults.next(LedgerCall::Read, fault);
            let seen = stage.visit(ANA, get("/")).await;
            assert!(is_store(&seen), "{seen:?}");
        }
        for (call, fault) in [
            (LiveCall::Access, LiveFault::Fails),
            (LiveCall::Live, LiveFault::Lost),
        ] {
            stage.live.faults.next(call, fault);
            let seen = stage.visit(ANA, get("/")).await;
            assert!(is_store(&seen), "{call:?}: {seen:?}");
        }
        assert_eq!(stage.came().len(), 0);
        assert!(stage.visit(ANA, get("/")).await.is_ok());
    });
}

/// Everything would be refused, and the check would say that the wish does not work.
#[test]
fn a_person_who_does_not_use_the_version_there_is_an_error() {
    play(async {
        let stage = Stage::new().await;
        let world = World::Test(stage.world.clone());
        let (ben, back) = (person(BEN), AccessChange::MoveTo(AppVersion::Main));
        let changed = stage
            .live
            .change_access(&world, &ben, &back, crate::stage::now());
        changed.await.unwrap();
        for name in [BEN, "teacher-1", "nobody"] {
            let seen = stage.visit(name, get("/")).await;
            let Err(VisitError::Store(StoreError::Failed { why })) = seen else {
                panic!("{name}: {seen:?}")
            };
            assert!(why.contains(name), "{why}");
        }
        assert_eq!(stage.came().len(), 0);
        assert!(stage.visit(ANA, get("/")).await.is_ok());
        // What she uses in the live world does not count.
        let ana = person(ANA);
        let elsewhere = stage.visits.visit(&stage.other_app, &ana, &get("/")).await;
        assert!(elsewhere.is_ok());
    });
}

#[test]
fn a_record_that_is_not_there_is_none_and_a_store_that_fails_is_an_error() {
    play(async {
        let stage = Stage::new().await;
        assert_eq!(stage.record(ANA, "a").await, Ok(None));
        for fault in [LiveFault::Fails, LiveFault::Lost] {
            stage.live.faults.next(LiveCall::Record, fault);
            stage.record(ANA, "a").await.unwrap_err();
        }
        saves(&stage).await.unwrap();
        assert_eq!(stage.record(ANA, "a").await, Ok(Some(json!(1))));
        assert_eq!(stage.record(BEN, "a").await, Ok(None));
    });
}
