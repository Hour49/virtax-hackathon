//! What the app tells somebody about their wish, with a real builder and a real trial: that they can make one, how it
//! went, and where the new thing is. `tests/frame` has the rules one by one.

use crate::browser::{APP, MANAGE, Shown, TRY, selector};
use crate::stage::{BEN, play};
use crate::town::{ALREADY, NASTY_LINK, NOTES, Person, SCRIPTS, STEPS, Town, is, link_of, shown};
use control::frame::SESSION_COOKIE;
use http::Request;
use yours_testkit::ledger::{LedgerCall, LedgerFault};

const LOOK_AROUND: &str = "Look around, then decide.";

/// The lines under the bar, and where their links lead.
fn hears(page: &Shown) -> (Vec<String>, Vec<String>) {
    assert!(page.has_frame(), "{}", page.html);
    let (parsed, line) = (page.parsed(), selector("[role=\"status\"]"));
    let lines = parsed.select(&line).map(|one| one.text().collect());
    (lines.collect(), page.all("[role=\"status\"] a", "href"))
}

fn line(says: &str, leads_to: &str) -> (Vec<String>, Vec<String>) {
    let leads_to = format!("https://{leads_to}/");
    (vec![says.to_owned()], vec![leads_to])
}

fn nothing() -> (Vec<String>, Vec<String>) {
    (vec![], vec![])
}

async fn sent(words: &str) -> (Town, Person) {
    let town = Town::new().await;
    let mut ben = town.signs_in(BEN).await;
    let page = ben.opens("/").await;
    ben.sends(&page, words).await;
    (town, ben)
}

/// Beside the label, in the colour of our main buttons.
fn button(page: &Shown) -> Vec<String> {
    let (parsed, what) = (page.parsed(), selector("header.bar > a.button.main"));
    let all = parsed.select(&what);
    all.map(|one| one.text().collect()).collect()
}

#[test]
fn the_app_tells_how_a_wish_goes() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let first = ben.browser.open(APP, "/").await;
        assert_eq!(
            (button(&first), hears(&first)),
            (vec!["Make a wish".to_owned()], nothing())
        );
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        let waits = ben.browser.open(APP, "/").await;
        assert_eq!((button(&waits), hears(&waits)), (vec![], nothing()));
        town.builds().await;
        let ready = line("Your wish is ready. Try it", TRY);
        assert_eq!(hears(&ben.browser.open(APP, "/").await), ready);
        let yes = ben.opens("/trial/yes").await;
        is(&ben.presses(&yes, "/trial/yes").await, "their own app");
        assert_eq!(hears(&ben.browser.open(APP, "/").await), nothing());
    });
}

/// The ledger has the reason beside the wish. "We didn't build it" would sound like a failure when there is nothing
/// to build.
#[test]
fn a_wish_that_the_app_can_do_already_is_no_failure() {
    play(async {
        for (words, says) in [
            (SCRIPTS, "We didn't build your wish. See why"),
            (ALREADY, "Your wish: the app can do this already. See where"),
        ] {
            let (town, mut ben) = sent(words).await;
            town.builds().await;
            let page = ben.browser.open(APP, "/").await;
            assert_eq!(hears(&page), line(says, MANAGE));
            assert_eq!(hears(&ben.browser.open(APP, "/").await), nothing());
        }
    });
}

/// The row says that it was not built. Why, only the operation says.
#[test]
fn without_the_reason_the_line_says_what_is_true_for_both() {
    play(async {
        let (town, mut ben) = sent(ALREADY).await;
        town.builds().await;
        let faults = &town.ours.ledger.faults;
        faults.next(LedgerCall::ReadOperation, LedgerFault::Damaged);
        let page = ben.browser.open(APP, "/").await;
        assert_eq!(faults.left(), 0, "nobody asked for the reason");
        let says = line("We didn't build your wish. See why", MANAGE);
        assert_eq!(hears(&page), says);
    });
}

/// The sentences in the bar of the trial, to the letter.
fn trial_bar(page: &Shown) -> String {
    assert!(page.has_frame(), "{}", page.html);
    let (parsed, what) = (page.parsed(), selector("header.trial p"));
    let sentences = parsed.select(&what);
    let sentences: Vec<String> = sentences.map(|one| one.text().collect()).collect();
    sentences.join(" ")
}

#[test]
fn a_trial_says_where_the_new_thing_is_if_the_check_has_proved_it() {
    play(async {
        for (words, says) in [
            (NOTES, "New on the first page: \"My notes\"."),
            // Its test opens the new page by its address, so nobody knows a link.
            (STEPS, LOOK_AROUND),
        ] {
            let (town, mut ben) = sent(words).await;
            town.builds().await;
            let bar = trial_bar(&ben.browser.open(TRY, "/").await);
            assert!(bar.contains(says), "{bar}");
            let both = ["New on the first page", LOOK_AROUND].map(|one| bar.contains(one));
            assert_ne!(both[0], both[1], "{bar}");
            assert!(
                bar.contains("Until you say yes, your own app stays as it is."),
                "{bar}"
            );
        }
    });
}

/// `Browser` looks at each page for markup that came from a text. This one also brings a link of its own.
#[test]
fn the_name_of_the_new_thing_is_only_a_short_text() {
    play(async {
        let (town, mut ben) = sent(NASTY_LINK).await;
        town.builds().await;
        let page = ben.browser.open(TRY, "/").await;
        let short: String = link_of(NASTY_LINK).chars().take(60).collect();
        let says = format!("New on the first page: \"{short}…\".");
        assert!(trial_bar(&page).contains(&says), "{}", trial_bar(&page));
        assert_eq!(page.all("header.trial bdi", "dir").len(), 1);
        for link in page.all("header.trial a", "href") {
            assert!(
                link == "/"
                    || link.starts_with("https://app.")
                    || link.starts_with("https://manage."),
                "{link}"
            );
        }
        assert_eq!(page.all("header.trial a", "href").len(), 4);
    });
}

/// Nobody is kept from trying their wish because we can't say where it is.
#[test]
fn a_trial_opens_also_when_nobody_knows_where_to_look() {
    play(async {
        let (town, mut ben) = sent(NOTES).await;
        town.builds().await;
        let faults = &town.ours.ledger.faults;
        faults.next(LedgerCall::ReadOperation, LedgerFault::Fails);
        let bar = trial_bar(&ben.browser.open(TRY, "/").await);
        assert_eq!(faults.left(), 0, "nobody asked for the check");
        assert!(bar.contains(LOOK_AROUND), "{bar}");
    });
}

/// The program hands over whether there is an AI. Without one, the button would lead to a "no".
#[test]
fn the_program_asks_for_a_wish_only_with_an_ai() {
    play(async {
        for has_ai in [true, false] {
            let town = Town::with(|ports| {
                if !has_ai {
                    ports.ai = None;
                }
            })
            .await;
            let ben = town.signs_in(BEN).await;
            let key = ben.browser.session(APP).await.unwrap().key;
            let request = Request::get("/")
                .header("host", APP)
                .header("cookie", format!("{SESSION_COOKIE}={}", key.expose()));
            let app = town.program(|program| program.sites.app.clone());
            let page = shown(app.answer(request.body(vec![]).unwrap()).await);
            assert!(page.has_frame(), "{}", page.html);
            assert_eq!(button(&page).len(), usize::from(has_ai), "{}", page.html);
        }
    });
}
