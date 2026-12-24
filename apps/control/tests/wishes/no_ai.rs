//! Without an AI nobody can make a wish. Everything else works.

use crate::stage::{BEN, play};
use crate::town::{CLOCK, STEPS, Town, is, typed};
use control::manage::wishes::words::WORDS;

#[test]
fn nobody_can_send_a_wish() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let old = ben.opens("/").await;
        town.starts_with(|ports| ports.ai = None).await;
        let page = ben.opens("/").await;
        is(&page, "no wish, no AI");
        assert_eq!(page.all(&format!("[name=\"{WORDS}\"]"), "name"), [""; 0]);
        // The page was open when the program started again.
        let page = ben.sends(&old, STEPS).await;
        is(&page, "sent without an AI");
        assert_eq!(typed(&page), STEPS);
        assert_eq!(town.made().await, []);
        assert_eq!(town.rows().await.open, []);
    });
}

#[test]
fn the_rest_works() {
    play(async {
        for (answer, shows) in [
            ("/trial/yes", "their own app, no AI"),
            ("/trial/no", "the trial is over, no AI"),
        ] {
            let town = Town::new().await;
            let mut ben = town.signs_in(BEN).await;
            let page = ben.opens("/").await;
            ben.sends(&page, STEPS).await;
            town.builds().await;
            town.starts_with(|ports| ports.ai = None).await;
            is(&ben.opens("/").await, "ready");
            let question = ben.opens(answer).await;
            let page = ben.presses(&question, answer).await;
            is(&page, shows);
            if answer == "/trial/no" {
                continue;
            }
            let wish = town.made().await[0].id.to_string();
            let page = ben.chooses(&page, "main").await;
            is(&page, "the normal app");
            is(&ben.chooses(&page, &wish).await, "their own app, no AI");
        }
    });
}

/// It was sent while there was an AI. Nobody can go on with it, and nobody throws it away.
#[test]
fn an_open_wish_is_kept() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let page = ben.opens("/").await;
        ben.sends(&page, CLOCK).await;
        let before = town.rows().await;
        town.starts_with(|ports| ports.ai = None).await;
        is(&ben.opens("/").await, "in line, it is next");
        assert_eq!(town.rows().await, before);
    });
}
