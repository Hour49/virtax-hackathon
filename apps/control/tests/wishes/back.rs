//! "You can go back at any time": to the normal app and to every app that they said yes to, also after an
//! update.

use crate::browser::Shown;
use crate::buttons::kept;
use crate::reader::read;
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, SCRIPTS, Town, is};
use std::collections::BTreeMap;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::ReleaseState;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{
    OldVersionSafety, OldVersionTest, TestedVersion, UpdateRecord, UpdateState, VersionRecord,
};
use yours_testkit::build::{built, family, operation, release, update, version, wish};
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

/// The question is about the app that they chose, and that can be another one of their own.
#[test]
fn the_question_remembers_where_they_wanted_to_go() {
    play(async {
        let town = Town::new().await;
        let mut ana = town.signs_in(ANA).await;
        let page = ana.opens("/").await;
        ana.sends(&page, CLOCK).await;
        let asks = ana.chooses(&page, "colours").await;
        is(&asks, "another app of theirs ends the wish");
        is(&ana.presses(&asks, "/use").await, "their own app");
        assert_eq!(*town.row(ANA).await.version(), wish("colours"));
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

/// `release-2` is live, and the update is over. It found these old versions safe with the new data.
pub async fn is_updated(town: &Town, safe: &[&str]) {
    let stage = town.stage();
    stage.switch().await;
    let mut versions = BTreeMap::new();
    for id in safe.iter().map(|id| version(id)) {
        let build = town.version(&id).await.build.unwrap().hash;
        let safety = OldVersionSafety::Safe;
        let tested = TestedVersion {
            old_version: Some(OldVersionTest { build, safety }),
            ..TestedVersion::default()
        };
        versions.insert(id, tested);
    }
    let update = UpdateRecord {
        id: update("update-1"),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::Done,
        switch: Some(operation("the-switch")),
        versions,
        used_before: [].into(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: true,
    };
    stage.ledger.save_update(&update).await.unwrap();
}

/// The apps that this page has a button for.
fn offers(page: &Shown) -> Vec<String> {
    page.all("form[action=\"/use\"] input[name=\"version\"]", "value")
}

/// The update built `steps` again, and `colours` could not come along.
#[test]
fn after_an_update_the_new_version_is_the_one_that_they_get() {
    play(async {
        let town = Town::new().await;
        let mut ana = town.signs_in(ANA).await;
        let old = ana.opens("/").await;
        is(&old, "the normal app");
        is_updated(&town, &[]).await;
        let stage = town.stage();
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
        assert_eq!(offers(&page), ["steps-again"]);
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

/// The update could not build `steps` again. But the old version is safe with the new data, so they stayed on it,
/// and they can come back to it, too. Nobody has tested `colours`.
#[test]
fn an_old_version_that_is_safe_can_be_used_again() {
    play(async {
        let town = Town::new().await;
        town.stage().moves_to(ANA, "steps").await;
        let mut ana = town.signs_in(ANA).await;
        let old = ana.opens("/").await;
        assert_eq!(offers(&old), ["main", "colours"]);
        is_updated(&town, &["steps"]).await;

        let own = ana.opens("/").await;
        is(&own, "their own app");
        assert_eq!(offers(&own), ["main"]);
        let normal = ana.chooses(&own, "main").await;
        is(&normal, "the normal app");
        assert_eq!(offers(&normal), ["steps"]);
        is(&ana.chooses(&normal, "steps").await, "their own app");
        let before = town.rows().await;
        assert_eq!(*town.row(ANA).await.version(), wish("steps"));
        is(&ana.chooses(&old, "colours").await, "their own app");
        assert_eq!(town.rows().await, before);
    });
}

/// What stands between the words of the wish and the button.
fn about_the_yes(page: &Shown) -> String {
    let text = read(&page.html);
    let line = text
        .lines()
        .find(|line| line.ends_with("go back at any time."));
    line.unwrap_or_else(|| panic!("{text}")).to_owned()
}

const ONLY_THEIRS: &str = "When you said yes, only your app changed. You can go back at any time.";

/// The page stands for as long as they use their version, and an update changes the app of everybody. So it must not
/// say that nobody else's app has changed.
#[test]
fn after_an_update_the_page_still_says_only_what_the_yes_did() {
    play(async {
        let town = Town::new().await;
        town.stage().moves_to(ANA, "steps").await;
        let mut ana = town.signs_in(ANA).await;
        assert_eq!(about_the_yes(&ana.opens("/").await), ONLY_THEIRS);

        is_updated(&town, &[]).await;
        let stage = town.stage();
        let mut again = VersionRecord {
            family: family("steps"),
            ..built("steps-again")
        };
        again.build.as_mut().unwrap().release = release("release-2");
        stage.ledger.save_version(&again).await.unwrap();
        stage.moves_to(ANA, "steps-again").await;
        let page = ana.opens("/").await;
        is(&page, "their own app");
        assert_eq!(about_the_yes(&page), ONLY_THEIRS);
    });
}

/// A shared version is the wish of one of them. Its author must not read that their wish has changed nobody else's
/// app, and the others have not made it.
#[test]
fn the_page_is_true_also_when_somebody_else_uses_the_version() {
    play(async {
        let town = Town::new().await;
        for name in [ANA, BEN] {
            town.stage().moves_to(name, "steps").await;
        }
        let mut ana = town.signs_in(ANA).await;
        assert_eq!(about_the_yes(&ana.opens("/").await), ONLY_THEIRS);
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        is(&page, "the app of somebody else");
        assert_eq!(about_the_yes(&page), "You can go back at any time.");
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
