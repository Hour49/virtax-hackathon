//! What the tests of the pages leave open: two tabs that are about different wishes, answers that get lost, and
//! trouble with one wish.

use crate::buttons::kept;
use crate::outside::Trouble;
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, SCRIPTS, STEPS, Town, is, reads};
use control::manage::wishes::words::VERSION;
use yours_core::operation::OperationState;
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::ReleaseState;
use yours_core::serves::{AppVersion, World};
use yours_core::version::WishState;
use yours_testkit::build::operation;
use yours_testkit::live::{LiveCall, LiveFault};

/// The page about the app has a form for another wish, and nobody can send one now.
#[test]
fn while_a_wish_is_open_the_first_page_is_about_it() {
    play(async {
        let (town, mut ben) = kept().await;
        let kept = town.made().await[0].id.clone();
        let page = ben.opens("/").await;
        ben.sends(&page, CLOCK).await;
        for path in ["/?app", &format!("/?again={kept}"), "/?still"] {
            is(&ben.opens(path).await, "in line, it is next");
        }
    });
}

/// A move leads to `/?app`, so that page must not depend on what became of a wish. "We can't show this" would read
/// as if the move had failed.
#[test]
fn trouble_with_a_wish_does_not_hide_the_app() {
    play(async {
        let (town, mut ben) = kept().await;
        let page = ben.opens("/").await;
        ben.sends(&page, CLOCK).await;
        town.outside.forget();
        ben.opens("/").await;
        // The last look at an operation is the one of the builder, and only it knows how far the wish is.
        let calls = town.outside.calls();
        let look = calls.iter().rposition(|name| *name == "operation");
        for (path, shows) in [
            ("/", "no answer from the stores"),
            ("/?app", "their own app"),
        ] {
            town.outside.forget();
            town.outside.trouble(look.unwrap(), Trouble::Lost);
            is(&ben.opens(path).await, shows);
        }
    });
}

/// Nobody can say if their wish is still open. So they are asked, and then they get there.
#[test]
fn trouble_with_a_wish_does_not_close_the_way_back() {
    play(async {
        let (town, mut ben) = kept().await;
        let old = ben.opens("/").await;
        ben.sends(&old, CLOCK).await;
        town.outside.forget();
        ben.chooses(&old, "main").await;
        let calls = town.outside.calls();
        let look = calls.iter().rposition(|name| *name == "operation");
        let fails = || {
            town.outside.forget();
            town.outside.trouble(look.unwrap(), Trouble::Lost);
        };
        fails();
        let question = ben.chooses(&old, "main").await;
        is(&question, "another app ends the wish");
        fails();
        is(&ben.presses(&question, "/use").await, "the normal app");
    });
}

/// They pressed it before, in another tab or before they went back in the browser. Meanwhile they try something, and
/// another move to the same app would end that.
#[test]
fn whoever_is_there_already_loses_nothing() {
    play(async {
        let (town, mut ben) = kept().await;
        let old = ben.opens("/").await;
        ben.sends(&old, CLOCK).await;
        town.builds().await;
        let question = ben.chooses(&old, "main").await;
        is(&question, "another app ends the wish");
        let page = ben.presses(&question, "/use").await;
        is(&page, "the normal app");
        ben.sends(&page, CLOCK).await;
        town.builds().await;
        let before = town.rows().await;
        for page in [&old, &question] {
            is(&ben.chooses(page, "main").await, "ready");
            assert_eq!(town.rows().await, before);
        }
    });
}

/// The yes was for the first wish, and it did not go through. "Keep this version?" would now be about the second one.
#[test]
fn trouble_with_an_old_answer_asks_nothing_about_a_newer_wish() {
    play(async {
        for answer in ["/trial/yes", "/trial/no"] {
            let town = Town::new().await;
            let mut ben = town.signs_in(BEN).await;
            let page = ben.opens("/").await;
            ben.sends(&page, STEPS).await;
            town.builds().await;
            let old = ben.opens(answer).await;
            let no = ben.opens("/trial/no").await;
            let page = ben.presses(&no, "/trial/no").await;
            ben.sends(&page, CLOCK).await;
            town.builds().await;
            let before = town.rows().await;
            let live = &town.stage().live;
            live.close_gate(&World::Live).await.unwrap();
            is(&ben.presses(&old, answer).await, "ready");
            assert_eq!(town.rows().await, before, "{answer}");
        }
    });
}

/// "We can't do this right now" would not be true: it is done.
#[test]
fn only_the_answer_got_lost() {
    play(async {
        for (question, action, shows) in [
            ("/trial/yes", "/trial/yes", "their own app"),
            ("/trial/no", "/trial/no", "the trial is over"),
            ("/", "/use", "the normal app"),
        ] {
            let (town, mut ben) = if action == "/use" {
                kept().await
            } else {
                let town = Town::new().await;
                let mut ben = town.signs_in(BEN).await;
                let page = ben.opens("/").await;
                ben.sends(&page, STEPS).await;
                town.builds().await;
                (town, ben)
            };
            let page = ben.opens(question).await;
            let faults = &town.stage().live.faults;
            for fault in [LiveFault::LostButDone, LiveFault::Fails] {
                faults.next(LiveCall::ChangeAccess, fault);
            }
            is(&ben.presses(&page, action).await, shows);
            assert_eq!(faults.left(), 0, "{action}");
        }
    });
}

/// No form of ours has such a version.
#[test]
fn a_form_about_nothing_changes_nothing() {
    play(async {
        let (town, mut ben) = kept().await;
        let before = town.rows().await;
        for (action, version) in [
            ("/trial/yes", "main"),
            ("/trial/no", ""),
            ("/use", ""),
            ("/use", "../steps"),
        ] {
            let request = ben.form(action, &[(VERSION.to_owned(), version.to_owned())]);
            let page = ben.browser.send(request).await;
            assert_eq!(page.status, 404, "{action} {version}");
        }
        assert_eq!(town.rows().await, before);
        assert_ne!(*town.row(BEN).await.version(), AppVersion::Main);
    });
}

/// It was sent while there was an AI. "Your wish was not sent" would not be true.
#[test]
fn a_wish_that_is_there_counts_also_without_an_ai() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let form = ben.opens("/").await;
        ben.sends(&form, CLOCK).await;
        town.starts_with(|ports| ports.ai = None).await;
        let before = town.rows().await;
        is(&ben.sends(&form, CLOCK).await, "in line, it is next");
        for other in [STEPS, ""] {
            is(&ben.sends(&form, other).await, "sent without an AI");
        }
        assert_eq!(town.rows().await, before);
    });
}

/// What they saved in the trial goes away with the wish, so the question says that. The one from before the trial
/// didn't, and it is no yes to it.
#[test]
fn nobody_loses_a_trial_without_having_read_it() {
    play(async {
        let town = Town::new().await;
        let mut ana = town.signs_in(ANA).await;
        let page = ana.opens("/").await;
        ana.sends(&page, STEPS).await;
        let early = ana.chooses(&page, "colours").await;
        reads(&early, "another app of theirs ends the wish");
        town.builds().await;
        let before = town.rows().await;
        let question = ana.presses(&early, "/use").await;
        reads(&question, "another app ends what they try");
        assert_eq!(town.rows().await, before);
        is(&ana.presses(&question, "/use").await, "their own app");
        assert_eq!(town.row(ANA).await.stored_trial(), None);
    });
}

/// Its row says that it was not built. Only why, nobody can say, because somebody took its operation back by hand.
#[test]
fn a_wish_that_has_ended_does_not_end_again() {
    play(async {
        let (town, mut ben) = kept().await;
        let old = ben.opens("/").await;
        ben.sends(&old, SCRIPTS).await;
        town.builds().await;
        let wish = town.made().await.pop().unwrap();
        assert_eq!(wish.state, WishState::NotBuilt);
        let (ledger, build) = (&town.stage().ledger, operation(wish.id.as_str()));
        let taken_back = ledger.set_state(&build, OperationState::Undone).await;
        taken_back.unwrap();
        is(&ben.opens("/").await, "no answer from the stores");
        is(&ben.chooses(&old, "main").await, "the normal app");
    });
}
