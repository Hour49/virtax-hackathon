//! `try.<host>`: the same frame, with a bar of ours above it.

use crate::around::{closed_frame, inside};
use crate::browser::{APP, MANAGE, NASTY, Ours, TRY};
use crate::stage::{ANA, play};
use control::frame::{TRIAL_NO, TRIAL_YES};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_testkit::ledger::{LedgerCall, LedgerFault};

#[test]
fn a_trial_shows_the_new_version_with_yes_and_no_outside_the_frame() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "colours").await;
        ours.stage.tries(ANA, "steps").await;
        let words = format!("Show me the next step first. {NASTY}");
        let change = |record: &mut yours_core::version::VersionRecord| {
            record.words = Text::new(words.clone()).unwrap();
        };
        ours.stage.change_version("steps", change).await;
        let mut ana = ours.browser();
        let now = ana.signs_in(ANA).await;
        assert!(now.all("a", "href").contains(&format!("https://{TRY}/")));
        assert_eq!(inside(&ours, &now).await, "colours");
        let page = ana.open(TRY, "/").await;
        assert_eq!(
            (page.status, page.host.as_str(), page.path.as_str()),
            (200, TRY, "/")
        );
        closed_frame(&page);
        assert!(page.text().contains(&words), "{}", page.text());
        let links = page.all("a", "href");
        // Only links: `manage` asks again before it changes something.
        for path in [TRIAL_YES, TRIAL_NO] {
            let link = format!("https://{MANAGE}{path}");
            assert_eq!(
                links.iter().filter(|one| **one == link).count(),
                1,
                "{links:?}"
            );
        }
        assert!(page.all("form", "action").is_empty());
        assert_eq!(inside(&ours, &page).await, "steps");
        ours.stage.watch.assert_clean();
    });
}

#[test]
fn without_a_trial_there_is_no_frame_and_no_bar() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        let page = ana.signs_in(ANA).await;
        assert!(!page.html.contains(TRY), "{}", page.html);
        let no_trial = |page: crate::browser::Shown| {
            assert_eq!(page.status, 404, "{}", page.html);
            assert!(!page.has_frame());
            let links = page.all("a", "href");
            assert_eq!(links, [format!("https://{APP}/")]);
        };
        no_trial(ana.open(TRY, "/").await);
        ours.stage.tries(ANA, "steps").await;
        assert!(ana.open(TRY, "/").await.has_frame());
        ours.stage.clock.pass(3600);
        no_trial(ana.open(TRY, "/").await);
    });
}

/// A yes to something that we can't name would be a guess.
#[test]
fn a_bar_without_the_words_of_the_wish_is_an_error() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.tries(ANA, "steps").await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        ana.open(TRY, "/").await;
        // The first or the second question to the ledger, whoever asks.
        ours.stage
            .ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        let page = ana.open(TRY, "/").await;
        assert_eq!((page.status, page.has_frame()), (502, false));
        ours.ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        let page = ana.open(TRY, "/").await;
        assert_eq!((page.status, page.has_frame()), (502, false));
        assert!(ana.open(TRY, "/").await.has_frame());
    });
}

/// While the trial was open they may have gone to another app, or said yes to this one. So the page can't
/// promise that their own app is the one from before.
#[test]
fn after_a_trial_the_page_says_only_what_is_true() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.moves_to(ANA, "colours").await;
        ours.stage.tries(ANA, "steps").await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        assert!(ana.open(TRY, "/").await.has_frame());
        ours.stage.moves_to(ANA, "steps").await;
        let page = ana.open(TRY, "/").await;
        assert_eq!(page.status, 404);
        assert_eq!(
            page.text(),
            "You are not trying a new version There is none, you have decided already, or the time to try \
             it is over. Go to my app"
        );
        assert_eq!(inside(&ours, &ana.open(APP, "/").await).await, "steps");
    });
}
