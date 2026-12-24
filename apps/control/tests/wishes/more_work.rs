//! What the tests of the works leave open. Most of them need no page: the wish is written down by hand.

use crate::outside::Trouble;
use crate::porter::Bad;
use crate::restart::sent;
use crate::stage::{ANA, BEN, play, settle};
use crate::town::{CLOCK, SCRIPTS, STEPS, Town, is, reads};
use crate::work::{pass, sends};
use control::manage::wishes::work::{Settling, Wishing};
use control::shell::settings::Restarts;
use control::shell::work::{Background, WorkState};
use std::time::Duration;
use tokio::time::Instant;
use yours_core::access::Role;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::ReleaseState;
use yours_core::ports::model::ModelError;
use yours_core::ports::system::Clock;
use yours_core::serves::{AppVersion, World};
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

/// Only the work with this name.
fn only(town: &Town, name: &str) -> Background {
    let mut work = town.program(|program| program.work.clone());
    work.retain(|one| one.name() == name);
    let restarts = Restarts {
        most: 5,
        within: Duration::from_secs(60),
    };
    Background::start(work, restarts)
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

/// Somebody works on it again after some trouble. So the page doesn't say that it waits, and nobody begins it once more,
/// also when somebody else wakes the works.
#[test]
fn a_wish_at_work_does_not_wait() {
    play(async {
        let (town, mut ben) = sent().await;
        town.porter.sends_away(STEPS, Bad::Says(ModelError::Busy));
        let _works = town.works();
        settle().await;
        is(&ben.opens("/").await, "it waits");
        town.porter.turns.hold(true);
        pass(Wishing::PAUSE.as_secs()).await;
        is(&ben.opens("/").await, "the test is written");

        let mut teacher = town.signs_in("teacher-1").await;
        let form = teacher.opens("/").await;
        teacher.sends(&form, CLOCK).await;
        settle().await;
        assert_eq!(town.porter.turns.waiting(), [STEPS, CLOCK]);
        for who in [&mut ben, &mut teacher] {
            is(&who.opens("/").await, "the test is written");
        }
    });
}

/// The works go on until a trial is about to begin, and stop right there.
async fn a_trial_is_about_to_begin(town: &Town) -> Background {
    let turns = &town.outside.turns;
    turns.hold(true);
    let works = town.works();
    settle().await;
    while !turns.waiting().iter().any(|name| name == "change_access") {
        turns.let_go(0);
        settle().await;
    }
    works
}

/// The copy of an update closes the gate for some seconds. The wish waits for one pause then, as after any other
/// trouble, also if the program ends meanwhile and starts again. What has begun is not begun once more.
#[test]
fn a_trial_that_meets_a_closed_gate_waits_for_one_pause() {
    play(async {
        for ends in [false, true] {
            let (town, mut ben) = sent().await;
            let mut works = a_trial_is_about_to_begin(&town).await;
            let live = &town.stage().live;
            live.close_gate(&World::Live).await.unwrap();
            town.outside.turns.hold(false);
            settle().await;
            if ends {
                drop(works);
                town.starts_with(|_| {}).await;
                works = town.works();
                settle().await;
            }
            let meanwhile = ben.opens("/").await;
            pass(2).await;
            live.open_gate(&World::Live).await.unwrap();
            pass(Wishing::PAUSE.as_secs()).await;
            is(&ben.opens("/").await, "ready");
            is(&meanwhile, "it waits");
            let begun = town.row(BEN).await;
            pass(2 * Wishing::LONGEST.as_secs()).await;
            assert_eq!(town.row(BEN).await, begun, "the program ended: {ends}");
            drop(works);
        }
    });
}

/// Each try of the five older ones takes five minutes until it fails, as a call to virtax may. By then the pause of
/// two others is always over.
#[test]
fn slow_trouble_holds_up_nobody() {
    play(async {
        let town = Town::new().await;
        let slow = ["pupil-1", "pupil-2", "pupil-3", "pupil-4", "teacher-1"]
            .map(|name| (name, format!("{STEPS} {name}")));
        for (name, words) in &slow {
            town.porter.sends_away(words, Bad::Slow(300));
            sends(&town, name, words).await;
        }
        let mut parent = sends(&town, "parent-1", CLOCK).await;
        let _works = town.works();
        settle().await;
        is(&parent.opens("/").await, "in line, more before it");
        // Everybody had a first try, and nobody has a second one yet.
        pass(610).await;
        is(&parent.opens("/").await, "ready");
        // Those with trouble take turns, or the youngest of them would have to wait until the others are done.
        pass(3_600).await;
        let tries = slow.map(|(_, words)| town.porter.times(&words).len());
        assert!(tries.iter().all(|tries| *tries >= 4), "{tries:?}");
    });
}

/// Ana's wish had trouble, so it comes after Ben's.
#[test]
fn whoever_has_to_wait_does_not_count_in_line() {
    play(async {
        let town = Town::with(|ports| ports.ai.as_mut().unwrap().at_once = 1).await;
        town.porter.sends_away(SCRIPTS, Bad::Says(ModelError::Busy));
        let _works = town.works();
        let mut ana = sends(&town, ANA, SCRIPTS).await;
        settle().await;
        is(&ana.opens("/").await, "it waits");
        town.porter.turns.hold(true);
        sends(&town, "teacher-1", CLOCK).await;
        settle().await;
        let mut ben = sends(&town, BEN, STEPS).await;
        reads(&ben.opens("/").await, "in line, one before it");
    });
}

/// For a minute, nobody can read which wishes are open. The works ask now and then, and not all the time.
#[test]
fn a_silent_ledger_keeps_no_processor_busy() {
    play(async {
        let town = taken().await;
        let failures = 60 / Wishing::PAUSE.as_secs() as usize;
        for number in 0..failures {
            town.outside.trouble(number, Trouble::Lost);
        }
        let _works = only(&town, "wishing");
        pass(30).await;
        let calls = town.outside.calls().len();
        assert!(calls < failures, "{calls} calls in half a minute");
        pass(60).await;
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
        let works = only(&town, "settling");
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
        let works = only(&town, "settling");
        settle().await;
        assert_eq!(town.outside.calls().len(), 1);
        let before = Instant::now();
        let cut_off = works.stop(Duration::from_secs(10)).await;
        assert_eq!(cut_off, [""; 0]);
        assert!(before.elapsed() < Duration::from_secs(1));
    });
}
