//! Nobody can build on somebody else's wish yet (#50): that is not decided, and it needs tests of its own (spec 06,
//! "Building on top"). **`Joins` may be connected only when this passes.** Until then nobody gets to use the version of
//! somebody else, so nothing else stops such a wish.

use crate::browser::Shown;
use crate::reader::read;
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, Town, is, reads, typed};
use crate::words::{Known, known_by};
use yours_core::ports::live::AccessChange;
use yours_core::serves::AppVersion;
use yours_testkit::build::{person, version};

/// Refused, with the words that they typed.
fn is_refused(page: &Shown) {
    assert_eq!(page.status, 409, "{}", page.html);
    assert_eq!(typed(page), CLOCK);
    // They have no open wish, so there is nothing to wait for.
    let says = Known::read(page.status, &read(&page.html));
    assert_ne!(says, known_by("one at a time"));
}

#[test]
fn nothing_is_built_on_the_wish_of_somebody_else() {
    play(async {
        let town = Town::new().await;
        assert_eq!(town.version(&version("steps")).await.author, person(ANA));
        let mut ben = town.signs_in(BEN).await;
        // The first tab is from the time when he used the normal app.
        let old_tab = ben.opens("/").await;
        town.stage().moves_to(BEN, "steps").await;
        // A new one has no form for a wish, wherever they look.
        for path in ["/", "/?app", "/?again=steps"] {
            let new_tab = ben.opens(path).await;
            reads(&new_tab, "the app of somebody else");
        }

        let before = town.rows().await;
        // Not followed: a wish that was taken answers with another address.
        let page = town.answers(ben.wish(&old_tab, CLOCK)).await;
        is_refused(&page);
        assert_eq!(town.rows().await, before);
        assert_eq!(town.model.asked(), []);

        // The app that they use decides, and nothing else.
        let back = AccessChange::MoveTo(AppVersion::Main);
        town.stage().change(BEN, back).await;
        is(&ben.sends(&old_tab, CLOCK).await, "in line, it is next");
        assert_eq!(town.made().await[0].parent, AppVersion::Main);
    });
}
