//! Golden path 2: the app is updated, and a user is switched only if every check passes.
//!
//! The new release changes the format of the data: the old app shows a broken page with the new data, and
//! the new app with the old. Three people have a wish. One is carried over, one is built again, and one
//! fails each try. The router, the access check, the check runner and its visits, the copy, the switch
//! and the run are the real ones. virtax, the databases, the rebuild and the comparison of pages are
//! fakes (`updates::rebuild` and `updates::compare` have tests of their own). So is the test school of the
//! new release: `live-database.sh` makes the real one on Postgres. `whole-update.sh` runs one update with all of
//! that real, except virtax.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod app;
mod by_itself;
#[path = "../../../../crates/access/tests/support/held.rs"]
mod held;
mod locked_out;
mod lost_answer;
mod on_the_page;
#[allow(dead_code)]
#[path = "../../../../crates/updates/tests/run/outside.rs"]
mod outside;
/// How the owner of the live run reads our pages. Here it gets the real ones.
#[allow(dead_code)]
#[path = "live/owner.rs"]
mod owner;
#[allow(dead_code)]
#[path = "../copy_switch/live/savers.rs"]
mod savers;
#[allow(dead_code)]
#[path = "../shell/stage.rs"]
mod shell;
mod slow_data;
mod town;

use app::BROKEN;
use std::cell::Cell;
use std::time::Duration;
use tokio::time::sleep;
use town::{ANA, BEN, Town, VISITOR, ZOE};
use yours_core::ports::live::Gate;
use yours_core::ports::live::ReleaseState;
use yours_core::serves::World;
use yours_testkit::build::release;
use yours_updates::run::{How, Now};

/// What our page says around the normal app.
const LEFT_BEHIND: &str = "your version could not come along";

const CAME_ALONG: &str = "The app was updated, and your version came along.";

/// The whole update, until it has switched. The answer is how often somebody opened the app meanwhile.
async fn goes_on_while_people_use_the_app(town: &Town) -> usize {
    let is_over = Cell::new(false);
    let update = async {
        let mut now = Now::GoOn;
        while now == Now::GoOn {
            now = town.updates.go_on().await;
        }
        is_over.set(true);
        now
    };
    let people = async {
        let mut pages = 0;
        while !is_over.get() {
            for name in [ANA, BEN, ZOE, VISITOR] {
                town.uses_the_app(name).await;
                pages += 1;
                sleep(Duration::from_millis(1)).await;
            }
        }
        pages
    };
    let (now, pages) = tokio::join!(update, people);
    let how = How::Switched;
    assert!(
        matches!(&now, Now::Over { how: found, .. } if *found == how),
        "{now:?}"
    );
    pages
}

#[tokio::test(start_paused = true)]
async fn the_update_moves_whom_it_can_and_keeps_the_others_safe() {
    let town = Town::new().await;
    for (name, wish) in [(ANA, "steps"), (BEN, "notes"), (ZOE, "dark")] {
        town.saves(name, "before the update").await;
        let page = town.sees(name).await;
        assert!(page.contains(&format!("the wish {wish} works")), "{page}");
        assert!(page.contains("old app"), "{page}");
        assert!(page.contains("before the update"), "{page}");
        assert!(!town.frame_of(name).await.contains(LEFT_BEHIND));
    }
    assert!(town.sees(VISITOR).await.contains("old app"));

    town.updates.begin(&release("release-2")).await.unwrap();
    let pages = goes_on_while_people_use_the_app(&town).await;
    assert!(pages > 50, "{pages} pages");
    // The people went on while each version was tested, and some waited at the gate.
    let seen = town.seen.lock().unwrap().clone();
    assert!(
        seen.contains("old app") && seen.contains("new app"),
        "{seen:?}"
    );

    for (name, wish) in [(ANA, "steps"), (BEN, "notes")] {
        assert!(town.frame_of(name).await.contains(CAME_ALONG));
        let page = town.sees(name).await;
        assert!(page.contains("new app"), "{page}");
        assert!(page.contains(&format!("the wish {wish} works")), "{page}");
        assert!(page.contains("before the update"), "{name} lost a record");
        town.saves(name, "after the update").await;
        assert!(town.sees(name).await.contains("after the update"));
        assert!(!town.frame_of(name).await.contains(LEFT_BEHIND));
    }

    // Zoe is safe on the normal app, hears why, and nothing of hers is gone.
    let page = town.sees(ZOE).await;
    assert!(
        page.contains("new app") && !page.contains("the wish"),
        "{page}"
    );
    let frame = town.frame_of(ZOE).await;
    assert!(frame.contains(LEFT_BEHIND), "{frame}");
    assert_eq!(
        town.record(ZOE, "dark").await,
        Some("before the update".into())
    );
    let page = town.frame_of(VISITOR).await;
    assert!(
        !page.contains(LEFT_BEHIND),
        "nothing happened to them: {page}"
    );

    assert_eq!(town.live.gate(&World::Live).await, Ok(Gate::Open));
    assert_eq!(town.updates.go_on().await, Now::NoUpdate);
}

/// Nobody has set up an AI, and the new release has a file of its own where Zoe's wish has one. "Not now" would be
/// the wrong answer for her: it would hold up the update for everybody, for ever.
#[tokio::test(start_paused = true)]
async fn without_an_ai_a_wish_that_does_not_fit_is_left_behind_and_the_update_goes_on() {
    let town = Town::without_an_ai().await;
    town.saves(ZOE, "before the update").await;
    town.updates.begin(&release("release-2")).await.unwrap();
    goes_on_while_people_use_the_app(&town).await;
    for (name, wish) in [(ANA, "steps"), (BEN, "notes")] {
        let page = town.sees(name).await;
        assert!(page.contains("new app"), "{page}");
        assert!(page.contains(&format!("the wish {wish} works")), "{page}");
    }
    let page = town.sees(ZOE).await;
    assert!(
        page.contains("new app") && !page.contains("the wish"),
        "{page}"
    );
    assert!(town.frame_of(ZOE).await.contains(LEFT_BEHIND));
    let saved = town.record(ZOE, "dark").await;
    assert_eq!(saved, Some("before the update".into()));
}

/// Everybody has the app open while the update goes on, and does nothing. The next click says what happened to
/// them.
#[tokio::test(start_paused = true)]
async fn whoever_has_the_app_open_hears_at_the_next_click_what_happened() {
    let town = Town::new().await;
    let mut open = vec![];
    for (name, says) in [
        (ANA, CAME_ALONG),
        (BEN, CAME_ALONG),
        (ZOE, LEFT_BEHIND),
        (VISITOR, "The app was updated."),
    ] {
        open.push((town.opens(name).await.unwrap(), says));
    }
    town.updates.begin(&release("release-2")).await.unwrap();
    while town.updates.go_on().await != Now::NoUpdate {}
    for (frame, says) in &open {
        let page = town.clicks_in(frame).await;
        assert!(page.contains(says), "{says}: {page}");
        assert!(!page.contains("out of date"), "{page}");
    }
}

/// The first piece of work is the copy of the live system. One save comes in each millisecond of it, so
/// some come while the database is paused. Nobody hears of that, and nothing is lost.
#[tokio::test(start_paused = true)]
async fn whoever_saves_while_the_copy_is_taken_only_waits() {
    let town = Town::new().await;
    town.updates.begin(&release("release-2")).await.unwrap();
    let people = [(ANA, "steps"), (BEN, "notes"), (ZOE, "dark")];
    let all = async {
        for number in 0..10 {
            let saves = people.map(|(name, _)| (name, format!("{name} {number}")));
            let [ana, ben, zoe] = &saves;
            tokio::join!(
                town.saves(ana.0, &ana.1),
                async {
                    sleep(Duration::from_millis(1)).await;
                    town.saves(ben.0, &ben.1).await;
                },
                async {
                    sleep(Duration::from_millis(2)).await;
                    town.saves(zoe.0, &zoe.1).await;
                }
            );
            sleep(Duration::from_millis(1)).await;
        }
    };
    let (now, ()) = tokio::join!(town.updates.go_on(), all);
    assert_eq!(now, Now::GoOn);
    for (name, wish) in people {
        let last = Some(format!("{name} 9").into());
        assert_eq!(town.record(name, wish).await, last);
    }
    assert_eq!(town.live.gate(&World::Live).await, Ok(Gate::Open));
}

/// The new version of a wish is right only with the new data, and the check sees that. So the fixture
/// would notice if the tests ran in a world without the change of the data.
#[tokio::test(start_paused = true)]
async fn the_old_app_is_broken_with_the_new_data_and_the_new_one_with_the_old() {
    let town = Town::new().await;
    assert!(!town.sees(ANA).await.contains(BROKEN));
    town.change_the_data().await;
    let page = town.page(ANA).await;
    assert!(page.contains(BROKEN), "{page}");
}

/// The plain new app does not pass the owner's check. Nobody notices anything.
#[tokio::test(start_paused = true)]
async fn a_new_release_that_is_broken_reaches_nobody() {
    let town = Town::with_a_new_app_that("shows nothing").await;
    town.saves(ANA, "before the update").await;
    town.updates.begin(&release("release-2")).await.unwrap();
    let mut now = Now::GoOn;
    while now == Now::GoOn {
        now = town.updates.go_on().await;
        for name in [ANA, BEN, ZOE, VISITOR] {
            assert!(town.sees(name).await.contains("old app"));
        }
    }
    let Now::Over { how, .. } = now else {
        panic!("{now:?}");
    };
    let How::Stopped { why } = how else {
        panic!("{how:?}");
    };
    assert!(why.contains("ExpectationFailed"), "{why}");
    assert!(town.sees(ANA).await.contains("before the update"));
    assert!(!town.frame_of(ZOE).await.contains(LEFT_BEHIND));
}
