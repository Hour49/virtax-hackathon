//! What an update did with a person: in the page that they still have open, and on the next one.

use crate::stage::{ANA, BEN, NICO, Stage, Tab, ZOE, enter, play};
use control::router::{OurPage, Show, View};
use yours_core::choice::{Notice, WhyNot};
use yours_testkit::build::release;
use yours_testkit::ledger::{LedgerCall, LedgerFault};

const WHY: WhyNot = WhyNot::DidNotWork;

/// Each person, the version that they use before the update, and what happens to them.
const PEOPLE: [(&str, Option<&str>, Notice); 4] = [
    (ANA, Some("steps"), Notice::VersionCameAlong),
    (BEN, Some("colours"), Notice::OldVersionStays(WHY)),
    (ZOE, Some("notes"), Notice::VersionLeftBehind(WHY)),
    (NICO, None, Notice::AppUpdated),
];

async fn school() -> Stage {
    let stage = Stage::new().await;
    stage.adds("notes", "release-1").await;
    for (name, version, _) in PEOPLE {
        if let Some(version) = version {
            stage.moves_to(name, version).await;
        }
    }
    stage
}

/// Everybody has the app open, and then the release changes.
#[test]
fn an_open_page_says_what_the_update_did_with_this_person() {
    play(async {
        let stage = school().await;
        let mut open: Vec<(Tab, View, Notice)> = vec![];
        for (name, _, notice) in PEOPLE {
            let tab = stage.opens(name, Show::Current).await;
            assert_eq!(tab.get("/").await.status(), 200);
            // Opened by our page, and the browser comes with the code only after the switch.
            let late = stage.view(name, Show::Current).await.unwrap();
            open.push((tab, late, notice));
        }
        let before = stage.watch.leases().len();
        stage.updates().await;
        for (tab, late, notice) in open {
            let says = OurPage::AfterUpdate { notice };
            assert_eq!(stage.ours(&tab.get("/").await), says);
            // Also at the second click.
            assert_eq!(stage.ours(&tab.get("/steps").await), says);
            assert_eq!(stage.ours(&stage.ask(enter(&late)).await), says);
        }
        // No app was asked for any of it.
        assert_eq!(stage.watch.leases().len(), before);
        stage.watch.assert_clean();
    });
}

#[test]
fn the_next_view_says_it_too_and_which_release_is_live() {
    play(async {
        let stage = school().await;
        for (name, _, _) in PEOPLE {
            let view = stage.view(name, Show::Current).await.unwrap();
            assert_eq!((view.notice, view.release), (None, release("release-1")));
        }
        stage.updates().await;
        for (name, version, notice) in PEOPLE {
            let view = stage.view(name, Show::Current).await.unwrap();
            // Only our page knows whether this browser has seen the older release.
            let notice = version.map(|_| notice);
            assert_eq!((view.notice, view.release), (notice, release("release-2")));
            let view = stage.view(name, Show::NormalApp).await.unwrap();
            assert_eq!(view.notice, None, "they chose the normal app");
        }
    });
}

/// The normal app that somebody has open next to their version is of the old release too. Nobody asked for
/// news of their version there.
#[test]
fn an_open_normal_app_says_only_that_it_was_updated() {
    play(async {
        let stage = school().await;
        let tab = stage.opens(ANA, Show::NormalApp).await;
        stage.updates().await;
        let notice = Notice::AppUpdated;
        let says = OurPage::AfterUpdate { notice };
        assert_eq!(stage.ours(&tab.get("/").await), says);
    });
}

/// The switch ends every trial. Our page says so when it is opened again.
#[test]
fn a_trial_that_the_update_ended_is_out_of_date() {
    play(async {
        let stage = school().await;
        stage.tries(NICO, "steps").await;
        let tab = stage.opens(NICO, Show::Trial).await;
        stage.updates().await;
        assert_eq!(stage.ours(&tab.get("/").await), OurPage::Moved);
    });
}

/// That the release is another one is certain. What it means for this person is not, so it is not said.
#[test]
fn if_the_ledger_fails_an_open_page_says_only_what_is_certain() {
    play(async {
        let stage = school().await;
        let tab = stage.opens(ZOE, Show::Current).await;
        stage.updates().await;
        let faults = &stage.ledger.faults;
        faults.next(LedgerCall::Read, LedgerFault::Fails);
        let notice = Notice::AppUpdated;
        let says = OurPage::AfterUpdate { notice };
        assert_eq!(stage.ours(&tab.get("/").await), says);
        assert_eq!(faults.left(), 0, "the ledger was asked");
        let notice = Notice::VersionLeftBehind(WHY);
        let says = OurPage::AfterUpdate { notice };
        assert_eq!(stage.ours(&tab.get("/").await), says);
    });
}

/// They said yes to a wish in another tab. No release changed, so nobody speaks of an update.
#[test]
fn a_person_who_moved_by_themselves_hears_nothing_of_an_update() {
    play(async {
        let stage = school().await;
        stage.updates().await;
        for (name, _, _) in PEOPLE {
            let tab = stage.opens(name, Show::Current).await;
            stage.back_to_main(name).await;
            assert_eq!(stage.ours(&tab.get("/").await), OurPage::Moved);
            let view = stage.view(name, Show::Current).await.unwrap();
            assert_eq!(view.notice, None, "{name} chose it");
        }
    });
}
