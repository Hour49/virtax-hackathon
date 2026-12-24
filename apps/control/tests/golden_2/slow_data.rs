//! Our data service stands still while a wish is tested, and the app says 502. That is no failure of the wish:
//! it costs no try, so nobody asks the AI (spec 02, "A read has 1.5 seconds"; spec 05, "Whose fault is it?").

use crate::town::{ANA, Town};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::ports::ledger::Ledger;
use yours_core::version::{TestedVersion, Try, Verdict};
use yours_testkit::build::{release, version};
use yours_updates::run::Now;

async fn steps(town: &Town) -> Option<TestedVersion> {
    let updates = town.ledger.updates().await.unwrap();
    updates[0].versions.get(&version("steps")).cloned()
}

/// Rounds that have begun and were not given back, and the number of the try.
async fn used(town: &Town) -> (u8, u8) {
    let row = steps(town).await.unwrap();
    let tries = row.tries.unwrap();
    let Try::Built(new) = &tries.last else {
        panic!("{:?}", tries.last);
    };
    assert!(new.found.is_empty(), "{:?}", new.found);
    let rounds = row.rounds.get(&new.build).copied();
    (rounds.unwrap_or(0), tries.number)
}

/// The next piece of work is the first round of tests of Ana's wish.
async fn before_the_tests() -> Town {
    let town = Town::new().await;
    town.updates.begin(&release("release-2")).await.unwrap();
    for _ in 0..100 {
        let row = steps(&town).await;
        let tries = row.and_then(|row| row.tries);
        if tries.is_some_and(|tries| matches!(tries.last, Try::Built(_))) {
            assert_eq!(used(&town).await, (0, 1));
            return town;
        }
        assert_eq!(town.updates.go_on().await, Now::GoOn);
    }
    panic!("the wish was never built");
}

async fn comes_along_at_the_first_try(town: &Town) {
    while town.updates.go_on().await != Now::NoUpdate {}
    let page = town.sees(ANA).await;
    assert!(page.contains("new app"), "{page}");
    assert!(page.contains("the wish steps works"), "{page}");
    let tries = steps(town).await.unwrap().tries.unwrap();
    assert_eq!(tries.number, 1);
}

/// The plain new app has the same trouble when we look, so the round is given back too.
#[tokio::test(start_paused = true)]
async fn data_that_stands_still_costs_a_wish_neither_a_try_nor_a_round() {
    let town = before_the_tests().await;
    town.data.holds.store(true, Ordering::SeqCst);
    // More often than a version has rounds.
    for _ in 0..5 {
        let asked = town.data.calls();
        let now = town.updates.go_on().await;
        assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
        assert!(town.data.calls() > asked, "nobody asked for data");
        assert_eq!(used(&town).await, (0, 1));
    }
    town.data.let_go();
    comes_along_at_the_first_try(&town).await;
}

/// It is over before we look at the plain new app, and a version can cause that too. So this round is used, and
/// still no try.
#[tokio::test(start_paused = true)]
async fn a_slow_moment_costs_a_wish_a_round_and_no_try() {
    let town = before_the_tests().await;
    town.data.holds.store(true, Ordering::SeqCst);
    let moment = async {
        sleep(Duration::from_millis(1600)).await;
        town.data.let_go();
    };
    let (now, ()) = tokio::join!(town.updates.go_on(), moment);
    assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
    assert_eq!(used(&town).await, (1, 1));
    comes_along_at_the_first_try(&town).await;
}

/// The doorman gives up before `control` has the request, so `control` knows nothing of it. The page of the version
/// is an error all the same.
#[tokio::test(start_paused = true)]
async fn a_request_that_never_reached_us_costs_a_wish_no_try() {
    let town = before_the_tests().await;
    town.gives_up.store(1, Ordering::SeqCst);
    assert_eq!(town.updates.go_on().await, Now::GoOn);
    assert_eq!(town.gives_up.load(Ordering::SeqCst), 0, "nobody asked");
    let tries = steps(&town).await.unwrap().tries.unwrap();
    let Try::Built(new) = &tries.last else {
        panic!("{:?}", tries.last);
    };
    let found: Vec<_> = new.found.values().collect();
    assert!(found.contains(&&Verdict::Unsure), "{found:?}");
    assert!(!found.contains(&&Verdict::Failed), "{found:?}");
    comes_along_at_the_first_try(&town).await;
}
