//! Somebody stays on their old version after an update, and wants something new.

use crate::back::is_updated;
use crate::reader::read;
use crate::stage::{ANA, play};
use crate::town::{CLOCK, Town, is};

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
