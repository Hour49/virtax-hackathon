//! Somebody stays on their old version after an update, and wants something new.

use crate::back::is_updated;
use crate::buttons::kept;
use crate::reader::read;
use crate::stage::{ANA, play};
use crate::town::{CLOCK, STEPS, Town, is, reads, typed};
use yours_core::serves::AppVersion;

/// 1. The update is over. Ana's `steps` could not be built again, and her old version is safe with the new data, so she
///    stays on it.
/// 2. "My wishes" has a field for another wish, and says that it is added to the app that she uses now. She sends one.
/// 3. Nobody can build on her version: it is for the old release. We know that before she types a word.
/// 4. She reads that her version "still waits for the last update", and that she can make a new wish "when it is done".
///    It is done. The tries to build a version again end with the update, so nobody works on hers, and whoever waits
///    waits until the owner has the next release. In the normal app the same wish is taken, and nobody says so.
///
/// The page may ask for no wish, as it does for the app of somebody else, or say what helps. It only must not make her
/// wait for something that is over.
#[test]
fn nobody_is_told_to_wait_for_an_update_that_is_over() {
    play(async {
        let town = Town::new().await;
        town.stage().moves_to(ANA, "steps").await;
        is_updated(&town, &["steps"]).await;
        let mut ana = town.signs_in(ANA).await;
        let mut page = ana.opens("/").await;
        is(&page, "their own app");
        let field = page.all("form[action=\"/wish\"] textarea", "name");
        if !field.is_empty() {
            is(&ana.sends(&page, CLOCK).await, "in line, it is next");
            town.builds().await;
            page = ana.opens("/").await;
        }
        assert_eq!(town.rows().await.open, [], "nobody works on anything");
        let text = read(&page.html);
        assert!(!text.contains("when it is done"), "{text}");
    });
}

/// What helps, and no page says it.
#[test]
fn the_same_wish_is_taken_in_the_normal_app() {
    play(async {
        let town = Town::new().await;
        town.stage().moves_to(ANA, "steps").await;
        is_updated(&town, &["steps"]).await;
        let mut ana = town.signs_in(ANA).await;
        let page = ana.opens("/").await;
        let page = ana.chooses(&page, "main").await;
        is(&page, "the normal app");
        is(&ana.sends(&page, CLOCK).await, "in line, it is next");
    });
}

/// We know before he types a word that nobody can build on his version, although it is safe with the new data.
#[test]
fn an_old_version_has_no_field_and_takes_no_wish() {
    play(async {
        let (town, mut ben) = kept().await;
        let his = town.made().await[0].id.to_string();
        // This tab is from the time before the update.
        let old_tab = ben.opens("/").await;
        reads(&old_tab, "their own app");
        is_updated(&town, &[&his]).await;
        for path in ["/", "/?app"] {
            reads(&ben.opens(path).await, "their own app, an old version");
        }
        let again = ben.opens(&format!("/?again={his}")).await;
        reads(&again, "an earlier wish again, on an old version");

        let before = town.rows().await;
        // Not followed: a wish that was taken answers with another address. The words are those of the table.
        let words = "And a clock.";
        let page = town.answers(ben.wish(&old_tab, words)).await;
        reads(&page, "on an old version");
        assert_eq!(town.rows().await, before);

        // As the page says, the normal app takes it, and there the old tab works, too.
        is(&ben.chooses(&again, "main").await, "the normal app");
        is(&ben.sends(&old_tab, words).await, "in line, it is next");
        assert_eq!(town.made().await[1].parent, AppVersion::Main);
    });
}

/// He sent it before the update, and its turn came after that. The page says what became of it, and then what he can do.
/// In the normal app his words are in the form again.
#[test]
fn a_wish_in_line_ends_with_the_update_and_its_words_are_kept() {
    play(async {
        let (town, mut ben) = kept().await;
        let his = town.made().await[0].id.to_string();
        let asked = town.model.asked().len();
        let page = ben.opens("/").await;
        is(&ben.sends(&page, STEPS).await, "in line, it is next");
        is_updated(&town, &[&his]).await;
        town.builds().await;
        let page = ben.opens("/").await;
        reads(&page, "not built, on an old version");
        assert_eq!(town.model.asked().len(), asked, "nobody pays for it");

        ben.chooses(&page, "main").await;
        let page = ben.opens("/").await;
        is(&page, "not built");
        assert_eq!(typed(&page), STEPS);
        is(&ben.sends(&page, STEPS).await, "in line, it is next");
    });
}
