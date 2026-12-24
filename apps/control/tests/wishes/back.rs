//! "You can go back at any time": to the normal app and to every app that they said yes to, also after an
//! update.

use crate::buttons::kept;
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, SCRIPTS, Town, is};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::ReleaseState;
use yours_core::serves::{AppVersion, World};
use yours_core::version::VersionRecord;
use yours_testkit::build::{built, family, release, wish};
use yours_testkit::live::{LiveCall, LiveFault};

#[test]
fn there_and_back() {
    play(async {
        let town = Town::new().await;
        town.stage().moves_to(ANA, "steps").await;
        let mut ana = town.signs_in(ANA).await;
        let mut page = ana.opens("/").await;
        is(&page, "their own app");
        for (to, shows) in [
            ("main", "the normal app"),
            ("steps", "their own app"),
            ("colours", "their own app"),
            ("main", "the normal app"),
        ] {
            page = ana.chooses(&page, to).await;
            is(&page, shows);
            assert_eq!(ana.browser.trail.last().unwrap(), "manage.yours.test/?app");
            let uses = AppVersion::try_from(to.to_owned()).unwrap();
            assert_eq!(*town.row(ANA).await.version(), uses);
        }
    });
}

/// The first answer is about the app, whatever became of their latest wish.
#[test]
fn after_a_choice_the_page_is_about_the_app() {
    play(async {
        let (town, mut ben) = kept().await;
        let page = ben.opens("/").await;
        ben.sends(&page, SCRIPTS).await;
        town.builds().await;
        let page = ben.opens("/").await;
        is(&page, "not built");
        is(&ben.chooses(&page, "main").await, "the normal app");
        is(&ben.opens("/").await, "not built");
    });
}

/// A wish is made for the app that they use, so another app ends it.
#[test]
fn an_open_wish_is_not_lost_by_accident() {
    play(async {
        for is_tried in [false, true] {
            let (town, mut ben) = kept().await;
            // Its buttons know of no open wish.
            let old = ben.opens("/").await;
            is(&ben.sends(&old, CLOCK).await, "in line, it is next");
            if is_tried {
                town.builds().await;
            }
            let before = town.rows().await;
            let asks = ben.chooses(&old, "main").await;
            is(&asks, "another app ends the wish");
            assert_eq!(town.rows().await, before);

            // They do want it.
            is(&ben.presses(&asks, "/use").await, "the normal app");
            let row = town.row(BEN).await;
            assert_eq!(
                (row.version(), row.stored_trial()),
                (&AppVersion::Main, None)
            );
            let page = ben.opens("/").await;
            if !is_tried {
                is(&page, "out of date");
            }
            is(&ben.sends(&page, CLOCK).await, "in line, it is next");
        }
    });
}

/// They said that one wish may end. That was about another one.
#[test]
fn a_yes_to_the_end_of_one_wish_ends_no_other() {
    play(async {
        let (town, mut ben) = kept().await;
        let page = ben.opens("/").await;
        ben.sends(&page, CLOCK).await;
        town.builds().await;
        let page = ben.opens("/").await;
        let old = ben.chooses(&page, "main").await;
        let no = ben.opens("/trial/no").await;
        let page = ben.presses(&no, "/trial/no").await;
        is(&ben.sends(&page, CLOCK).await, "in line, it is next");
        let before = town.rows().await;
        let asks = ben.presses(&old, "/use").await;
        is(&asks, "another app ends the wish");
        assert_eq!(town.rows().await, before);
        is(&ben.presses(&asks, "/use").await, "the normal app");
    });
}

/// `release-2` is live. The update built `steps` again, and `colours` could not come along.
#[test]
fn after_an_update_the_new_version_is_the_one_that_they_get() {
    play(async {
        let town = Town::new().await;
        let mut ana = town.signs_in(ANA).await;
        let old = ana.opens("/").await;
        is(&old, "the normal app");
        let stage = town.stage();
        stage.switch().await;
        let mut again = VersionRecord {
            family: family("steps"),
            ..built("steps-again")
        };
        again.build.as_mut().unwrap().release = release("release-2");
        stage.ledger.save_version(&again).await.unwrap();
        for id in ["steps", "colours"] {
            stage.change_version(id, |record| record.build = None).await;
        }

        let page = ana.opens("/").await;
        let buttons = page.all("form[action=\"/use\"] input[name=\"version\"]", "value");
        assert_eq!(buttons, ["steps-again"]);
        // The page from before the update still has the old ones.
        let before = town.rows().await;
        for id in ["steps", "colours"] {
            is(&ana.chooses(&old, id).await, "the normal app");
            assert_eq!(town.rows().await, before, "{id}");
        }
        is(&ana.chooses(&page, "steps-again").await, "their own app");
        assert_eq!(*town.row(ANA).await.version(), wish("steps-again"));
    });
}

#[test]
fn trouble_is_said_and_the_buttons_stay() {
    play(async {
        let town = Town::new().await;
        let mut ana = town.signs_in(ANA).await;
        let page = ana.opens("/").await;
        let live = &town.stage().live;
        let before = town.rows().await;
        live.close_gate(&World::Live).await.unwrap();
        let updating = ana.chooses(&page, "steps").await;
        is(&updating, "another app, but an update");
        live.open_gate(&World::Live).await.unwrap();
        live.faults.next(LiveCall::ChangeAccess, LiveFault::Fails);
        let trouble = ana.chooses(&updating, "steps").await;
        is(&trouble, "another app, but trouble");
        assert_eq!(town.rows().await, before);
        is(&ana.chooses(&trouble, "steps").await, "their own app");
    });
}
