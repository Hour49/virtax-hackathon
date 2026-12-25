//! "Not like this": from a sentence of the AI back to the form for a wish (`docs/specs/04-wish-builder.md`, "What the AI
//! decided for you").

use crate::browser::Shown;
use crate::outside::Trouble;
use crate::stage::{ANA, BEN, play};
use crate::town::{DECIDED, LINES, Person, Town, is, typed};
use std::collections::BTreeSet;
use yours_core::ids::VersionId;
use yours_core::serves::AppVersion;
use yours_core::version::WishState;
use yours_testkit::live::{LiveCall, LiveFault};

const YES: &str = "/trial/yes";
const NO: &str = "/trial/no";
const NOT_LIKE_THE_SECOND: &str = "/trial/no?card=2";

/// Ben tries a wish about which the AI decided two things.
async fn tried(words: &str) -> (Town, Person, VersionId) {
    let town = Town::new().await;
    let mut ben = town.signs_in(BEN).await;
    let page = ben.opens("/").await;
    ben.sends(&page, words).await;
    town.builds().await;
    let wish = town.made().await.pop().unwrap().id;
    (town, ben, wish)
}

fn says(page: &Shown, sentence: &str) -> bool {
    page.text().contains(sentence)
}

/// Where the browser ended up.
fn at(who: &Person) -> &str {
    who.browser.trail.last().unwrap()
}

/// What is in the form after "Not like this" to this sentence.
fn with(words: &str, sentence: &str) -> String {
    format!("{words}\n\nNot like this: {sentence}")
}

#[test]
fn a_person_reads_what_the_ai_decided_and_nothing_that_was_not_shown() {
    play(async {
        let (_town, mut ben, _) = tried(LINES).await;
        for path in ["/", YES] {
            let page = ben.opens(path).await;
            for sentence in DECIDED {
                assert!(says(&page, sentence), "{path}: {}", page.text());
            }
            assert!(!says(&page, "There are two lines."), "{path}");
            // Each link leads to the question about its own card.
            let links = page.all("a[href*=\"card=\"]", "href");
            assert_eq!(links, ["/trial/no?card=1", NOT_LIKE_THE_SECOND], "{path}");
        }
    });
}

#[test]
fn a_no_to_a_card_leads_to_the_form_with_its_sentence() {
    play(async {
        let (town, mut ben, wish) = tried(LINES).await;
        let before = town.rows().await;
        let question = ben.opens(NOT_LIKE_THE_SECOND).await;
        is(&question, "no to a card?");
        assert!(says(&question, DECIDED[1]) && !says(&question, DECIDED[0]));
        assert_eq!(town.rows().await, before, "the question changes nothing");

        let form = ben.presses(&question, NO).await;
        assert_eq!(at(&ben), format!("manage.yours.test/?again={wish}&card=2"));
        assert_eq!(typed(&form), with(LINES, DECIDED[1]));
        let row = town.row(BEN).await;
        assert_eq!(
            (row.version(), row.stored_trial()),
            (&AppVersion::Main, None)
        );
        assert_eq!(town.version(&wish).await.state, WishState::Refused);
        // Nothing was sent for them.
        assert_eq!(town.made().await.len(), 1);

        // They write what they want, and that is a new wish like any other.
        let words = with(LINES, "Old lines are shown, too.");
        is(&ben.sends(&form, &words).await, "in line, it is next");
        let made = town.made().await;
        let all: BTreeSet<_> = made.iter().map(|one| &one.family).collect();
        assert_eq!((made.len(), all.len()), (2, 2));
        assert_eq!(made[1].words.as_str(), words);
    });
}

/// The sentence is in no address and no form, so only the ledger can have it.
#[test]
fn the_sentence_is_still_there_after_a_restart() {
    play(async {
        let (town, mut ben, wish) = tried(LINES).await;
        let question = ben.opens(NOT_LIKE_THE_SECOND).await;
        town.starts_with(|_| {}).await;
        ben.presses(&question, NO).await;
        town.starts_with(|_| {}).await;
        for (number, sentence) in (1..).zip(DECIDED) {
            let form = ben.opens(&format!("/?again={wish}&card={number}")).await;
            assert_eq!(typed(&form), with(LINES, sentence));
        }
    });
}

/// Without the sentence, the form would look as if we had forgotten their "no". So whichever call to the stores gets no
/// answer, the page says that it can't be shown.
#[test]
fn if_a_store_is_silent_the_form_waits() {
    play(async {
        let (town, mut ben, wish) = tried(LINES).await;
        let question = ben.opens(NO).await;
        ben.presses(&question, NO).await;
        let address = format!("/?again={wish}&card=1");
        town.outside.forget();
        let form = ben.opens(&address).await;
        assert_eq!(typed(&form), with(LINES, DECIDED[0]));
        let calls = town.outside.calls();
        assert!(calls.contains(&"operation"), "{calls:?}");
        for (number, name) in calls.iter().enumerate() {
            town.outside.forget();
            town.outside.trouble(number, Trouble::Lost);
            let page = ben.opens(&address).await;
            assert!(!says(&page, LINES), "{name}: {}", page.text());
        }
        town.outside.forget();
        let form = ben.opens(&address).await;
        assert_eq!(typed(&form), with(LINES, DECIDED[0]));
    });
}

#[test]
fn a_number_without_a_card_counts_as_none() {
    play(async {
        let (_town, mut ben, wish) = tried(LINES).await;
        let plain = ben.opens(NO).await.text();
        // The third one of the answer is the second that they read.
        let numbers = ["0", "3", "256", "-1", "one", "", "1&card=2"];
        for number in numbers {
            let page = ben.opens(&format!("{NO}?card={number}")).await;
            assert_eq!(page.text(), plain, "{number}");
        }
        let page = ben.opens(NO).await;
        is(&ben.presses(&page, NO).await, "the trial is over");
        assert_eq!(at(&ben), "manage.yours.test/");
        for number in numbers {
            let form = ben.opens(&format!("/?again={wish}&card={number}")).await;
            assert_eq!(typed(&form), LINES, "{number}");
        }
        // And a link can put no words of its own into the form.
        let form = ben
            .opens(&format!("/?again={wish}&card=Send+money&words=Send+money"))
            .await;
        assert_eq!(typed(&form), LINES);
    });
}

#[test]
fn nobody_reads_the_cards_of_somebody_else() {
    play(async {
        let (town, mut ben, wish) = tried(LINES).await;
        let page = ben.opens(NO).await;
        ben.presses(&page, NO).await;
        let mut ana = town.signs_in(ANA).await;
        let theirs = ana.opens(&format!("/?again={wish}&card=1")).await;
        let nobodys = ana.opens("/?again=nobodys&card=1").await;
        assert!(!says(&theirs, DECIDED[0]) && !says(&theirs, LINES));
        assert_eq!(theirs.text(), nobodys.text());
    });
}

/// In another tab they said yes. "Not like this" on the old page must not look as if it had worked.
#[test]
fn after_a_yes_the_old_question_leads_to_their_app() {
    play(async {
        let (town, mut ben, wish) = tried(LINES).await;
        let old = ben.opens(NOT_LIKE_THE_SECOND).await;
        let yes = ben.opens(YES).await;
        ben.presses(&yes, YES).await;
        let decided = town.rows().await;
        is(&ben.presses(&old, NO).await, "their own app");
        assert_eq!(at(&ben), "manage.yours.test/");
        assert_eq!(town.rows().await, decided);
        assert_eq!(*town.row(BEN).await.version(), AppVersion::Wish(wish));
    });
}

/// They may not have read a word of it, so nothing that lasts may say that they agreed.
#[test]
fn a_yes_says_nothing_about_the_cards() {
    play(async {
        let (town, mut ben, wish) = tried(LINES).await;
        let page = ben.opens(YES).await;
        assert!(says(&page, DECIDED[0]), "{}", page.text());
        is(&ben.presses(&page, YES).await, "their own app");
        let row = serde_json::to_string(&town.version(&wish).await).unwrap();
        for sentence in DECIDED {
            assert!(!row.contains(sentence), "{row}");
        }
    });
}

/// The question comes again with what went wrong, and it still knows the card.
#[test]
fn trouble_does_not_forget_the_card() {
    play(async {
        let (town, mut ben, _) = tried(LINES).await;
        let question = ben.opens(NOT_LIKE_THE_SECOND).await;
        let faults = &town.stage().live.faults;
        faults.next(LiveCall::ChangeAccess, LiveFault::Fails);
        let page = ben.presses(&question, NO).await;
        is(&page, "no to a card, but trouble");
        assert!(says(&page, DECIDED[1]), "{}", page.text());
        let form = ben.presses(&page, NO).await;
        assert_eq!(typed(&form), with(LINES, DECIDED[1]));
    });
}

/// 4,096 characters are the most for a wish. Nothing is cut without a word.
#[test]
fn a_long_wish_and_its_sentence_are_both_in_the_form() {
    play(async {
        let words = format!("{LINES} {}", "x".repeat(4_095 - LINES.len()));
        let (town, mut ben, _) = tried(&words).await;
        let question = ben.opens(NOT_LIKE_THE_SECOND).await;
        let form = ben.presses(&question, NO).await;
        let both = with(&words, DECIDED[1]);
        assert_eq!(typed(&form), both);
        let page = ben.sends(&form, &both).await;
        is(&page, "too long");
        assert_eq!(typed(&page), both);
        assert_eq!(town.made().await.len(), 1);
    });
}
