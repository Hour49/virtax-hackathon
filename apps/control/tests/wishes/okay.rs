//! "Is it okay?" on the page of the person: while we ask, and after a "no" (spec 11).

use crate::stage::{BEN, play, settle};
use crate::town::{HARM, SCRIPTS, STEPS, Town, is, typed};
use yours_core::version::WishState;

#[test]
fn a_person_sees_that_we_check_if_their_wish_is_okay() {
    play(async {
        let town = Town::new().await;
        town.porter.okay.hold(true);
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, STEPS).await;
        let _works = town.works();
        settle().await;
        let page = ben.opens("/").await;
        let text = page.text();
        assert!(text.contains("We are working on your wish"), "{text}");
        assert!(
            text.contains("We are checking if your wish is okay"),
            "{text}"
        );
        // Until then, nobody has paid for a test.
        assert!(town.porter.came(STEPS).is_empty());

        town.porter.okay.hold(false);
        settle().await;
        is(&ben.opens("/").await, "ready");
    });
}

/// They read our words and never the AI's, that it can be wrong, and what they typed is there again.
#[test]
fn a_person_whose_wish_is_not_okay_reads_why() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, HARM).await;
        town.builds().await;
        let page = ben.opens("/").await;
        let text = page.text();
        for sentence in [
            "We didn't build this wish",
            "This looks like it would hurt somebody, or flood them with messages. We don't build that.",
            "An AI judged your words, and it can be wrong.",
            "Say it another way",
        ] {
            assert!(text.contains(sentence), "{sentence}: {text}");
        }
        assert_eq!(typed(&page), HARM);
        assert_eq!(town.made().await[0].state, WishState::NotBuilt);
        assert!(town.porter.came(HARM).is_empty(), "no question for a test");

        // They can say it in other words at once.
        ben.sends(&page, STEPS).await;
        town.builds().await;
        is(&ben.opens("/").await, "ready");
    });
}

/// The other reasons of a "no" come from us alone: no AI judged the words there.
#[test]
fn only_this_no_says_that_an_ai_judged_the_words() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, SCRIPTS).await;
        town.builds().await;
        let text = ben.opens("/").await.text();
        assert!(!text.contains("An AI judged your words"), "{text}");
    });
}
