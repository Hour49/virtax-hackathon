//! What the tests of the works leave open. These need no page: the wishes are written down by hand.

use crate::outside::Trouble;
use crate::stage::{BEN, play, settle};
use crate::town::{STEPS, Town};
use crate::work::pass;
use control::manage::wishes::work::{Settling, Wishing};
use control::shell::settings::Restarts;
use control::shell::work::{Background, WorkState};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;
use yours_core::access::Role;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::system::Clock;
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::version::{VersionRecord, WishState};
use yours_testkit::build::{built, family, person, version};
use yours_wishes::build::NewWish;

/// Ben's wish `STEPS` is written down. Nobody has woken the works.
async fn taken() -> Town {
    let town = Town::new().await;
    is_taken(&town).await;
    town.outside.forget();
    town
}

async fn is_taken(town: &Town) {
    let wish = NewWish {
        version: version("bens-wish"),
        family: family("bens-family"),
        author: person(BEN),
        role: Role::Pupil,
        words: Text::new(STEPS).unwrap(),
        parent: AppVersion::Main,
        at: town.stage().clock.now(),
    };
    let builder = town.program(|program| program.builder.clone());
    builder.take(wish).await.unwrap();
}

async fn state(town: &Town) -> WishState {
    town.version(&version("bens-wish")).await.state
}

/// Only the work that ends the trials.
fn settling(town: &Town) -> Background {
    let trials = town.program(|program| program.trials.clone());
    let restarts = Restarts {
        most: 5,
        within: Duration::from_secs(60),
    };
    Background::start(vec![Arc::new(Settling(trials))], restarts)
}

/// The browser was gone after the wish was written down and before the works were woken.
#[test]
fn a_wish_that_nobody_told_us_about_is_found() {
    play(async {
        let town = Town::new().await;
        let _works = town.works();
        settle().await;
        is_taken(&town).await;
        settle().await;
        assert_eq!(state(&town).await, WishState::Asked);
        pass(Wishing::LONGEST.as_secs()).await;
        assert_eq!(state(&town).await, WishState::Trying);
    });
}

/// Not only while the AI is asked. It costs the wish some time and nothing else, and no work is given up.
#[test]
fn a_panic_anywhere_only_takes_longer() {
    let calls = play(async {
        let town = taken().await;
        let _works = town.works();
        settle().await;
        assert_eq!(state(&town).await, WishState::Trying);
        (town.outside.calls(), town.model.spent_micro_dollars())
    });
    let (calls, paid) = calls;
    for (number, name) in calls.into_iter().enumerate() {
        play(async {
            let town = taken().await;
            town.outside.before(number, || panic!("planned"));
            let works = town.works();
            pass(2 * Wishing::LONGEST.as_secs()).await;
            let when = format!("at call {number}, {name}");
            assert_eq!(state(&town).await, WishState::Trying, "{when}");
            assert_eq!(town.model.spent_micro_dollars(), paid, "{when}");
            assert_eq!(town.rows().await.open, [], "{when}");
            let is_running = |one: &(&str, WorkState)| one.1 == WorkState::Running;
            let states = works.states();
            assert!(states.iter().all(is_running), "{when}: {states:?}");
        });
    }
}

/// A row that looks like a wish without a trial, and nobody knows it. It must not keep a processor busy.
#[test]
fn what_nobody_knows_is_not_tried_all_the_time() {
    play(async {
        let town = Town::new().await;
        let stray = VersionRecord {
            state: WishState::Checking,
            build: None,
            ..built("stray")
        };
        let ledger = &town.stage().ledger;
        ledger.save_version(&stray).await.unwrap();
        // Without this end, a mistake here would hang for ever.
        town.outside.before(2_000, || panic!("over 2,000 calls"));
        let _works = town.works();
        pass(1_000).await;
        let calls = town.outside.calls();
        let looks = calls.iter().filter(|name| **name == "open_operations");
        assert!(looks.count() < 100, "{} calls", calls.len());
        // And it holds up nobody.
        is_taken(&town).await;
        pass(Wishing::LONGEST.as_secs()).await;
        assert_eq!(state(&town).await, WishState::Trying);
    });
}

/// An old trial goes away in the next minute, whatever went wrong in this one.
#[test]
fn a_panic_does_not_end_the_settling() {
    play(async {
        let town = taken().await;
        town.builds().await;
        town.stage().clock.pass(8 * 24 * 3600);
        town.outside.forget();
        // The first two calls of each time.
        for number in [0, 1] {
            town.outside.before(number, || panic!("planned"));
        }
        let works = settling(&town);
        pass(Settling::EVERY.as_secs() + 1).await;
        assert_eq!(state(&town).await, WishState::Trying);
        pass(Settling::EVERY.as_secs()).await;
        assert_eq!(state(&town).await, WishState::Refused);
        assert_eq!(works.states(), [("settling", WorkState::Running)]);
    });
}

/// A machine or a store that doesn't answer keeps the program from ending no longer than anything else.
#[test]
fn a_stop_does_not_wait_for_the_settling() {
    play(async {
        let town = taken().await;
        town.outside.trouble(0, Trouble::CrashBefore);
        let works = settling(&town);
        settle().await;
        assert_eq!(town.outside.calls().len(), 1);
        let before = Instant::now();
        let cut_off = works.stop(Duration::from_secs(10)).await;
        assert_eq!(cut_off, [""; 0]);
        assert!(before.elapsed() < Duration::from_secs(1));
    });
}
