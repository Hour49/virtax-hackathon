//! What the widget does besides the table of spec 12: a text that comes back is sent again from where it stands, another app
//! is opened, the dot goes away, and without an AI all but the wishes work.

use crate::browser::{APP, Shown, TRY};
use crate::buttons::kept;
use crate::stage::{BEN, play, settle};
use crate::town::{
    CLOCK, NASTY_LINK, NOT_OKAY, NOTES, Person, SCRIPTS, STEPS, Town, fields, in_view, link_of,
    shown, typed,
};
use control::frame::{FORM_ID, escape};
use control::manage::wishes::words::{VERSION, WORDS};
use http::{Request, Response};
use yours_core::serves::AppVersion;
use yours_core::version::WishState;
use yours_testkit::live::{LiveCall, LiveFault};

const WISH: &str = "/wish";
const NO: &str = "/trial/no";

async fn answer(town: &Town, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let is_app = request.headers()["host"] == APP;
    let site = town.program(|program| {
        if is_app {
            program.sites.app.clone()
        } else {
            program.sites.trial.clone()
        }
    });
    site.answer(request).await
}

async fn looks(town: &Town, who: &Person, host: &str, path: &str) -> Shown {
    // Our script asks from a page, and each look here is one in a new tab.
    let view = town.opens_a_tab(who, host).await;
    let path = match view {
        Some(view) => in_view(path, &view),
        None => path.to_owned(),
    };
    shown(answer(town, who.browser.get(host, &path)).await)
}

/// The form of this piece, with these values in place of its own or besides them.
async fn sends(
    town: &Town,
    who: &Person,
    (host, page): (&str, &Shown),
    action: &str,
    change: &[(&str, &str)],
) -> Shown {
    let mut fields = fields(page, action, None);
    fields.retain(|(name, _)| !change.iter().any(|(known, _)| known == name));
    let all = fields.iter().map(|(a, b)| (a.as_str(), b.as_str()));
    let all: Vec<_> = all.chain(change.iter().copied()).collect();
    shown(answer(town, who.browser.post(host, action, &all)).await)
}

fn said(page: &Shown, name: &str) -> String {
    let mut found = page.all("section.wish", name);
    assert_eq!(found.len(), 1, "{}", page.html);
    found.remove(0)
}

/// Ben wishes for this in the panel, and it is built as far as it goes.
async fn wished(words: &str) -> (Town, Person) {
    let town = Town::new().await;
    let ben = town.signs_in(BEN).await;
    let page = looks(&town, &ben, APP, WISH).await;
    sends(&town, &ben, (APP, &page), WISH, &[(WORDS, words)]).await;
    town.builds().await;
    (town, ben)
}

/// `try` takes no wish, so the form there has to be one that it takes. Pressed twice, it is still one wish.
#[test]
fn a_text_that_came_back_is_sent_again_from_the_same_page() {
    play(async {
        let (town, ben) = wished(STEPS).await;
        let why = looks(&town, &ben, TRY, "/wish?no").await;
        let faults = &town.stage().live.faults;
        faults.next(LiveCall::Role, LiveFault::Fails);
        let again = [("because", "Bigger, please."), ("then", "again")];
        let back = sends(&town, &ben, (TRY, &why), NO, &again).await;
        assert_eq!(said(&back, "data-state"), "write", "{}", back.text());
        let made = town.made().await;
        assert_eq!((made.len(), made[0].state), (1, WishState::Refused));

        let whole = typed(&back);
        for _ in 0..2 {
            let page = sends(&town, &ben, (TRY, &back), NO, &[]).await;
            assert_eq!(said(&page, "data-state"), "line", "{}", page.text());
            assert_eq!(said(&page, "data-goes"), "app");
        }
        let made = town.made().await;
        assert_eq!(made.len(), 2);
        assert_eq!(made[1].words.as_str(), whole);
        assert_eq!(made[1].parent, AppVersion::Main);
    });
}

/// They kept it in another tab. An old "no" with a reason ends nothing, begins nothing, and loses no word.
#[test]
fn a_no_after_a_yes_begins_nothing() {
    play(async {
        let (town, ben) = wished(STEPS).await;
        let why = looks(&town, &ben, TRY, "/wish?no").await;
        let strip = looks(&town, &ben, TRY, WISH).await;
        sends(&town, &ben, (TRY, &strip), "/trial/yes", &[]).await;
        let before = town.rows().await;
        let again = [("because", "Bigger, please."), ("then", "again")];
        let page = sends(&town, &ben, (TRY, &why), NO, &again).await;
        assert_eq!(typed(&page), "Bigger, please.");
        assert_eq!(page.all(".problem", "class").len(), 1);
        assert_eq!(town.rows().await, before);
    });
}

/// The app in the frame is the one of before, so our script opens the page anew.
#[test]
fn another_app_is_opened_at_once() {
    play(async {
        let (town, ben) = kept().await;
        let page = looks(&town, &ben, APP, WISH).await;
        assert_eq!(said(&page, "data-goes"), "");
        let page = sends(&town, &ben, (APP, &page), "/use", &[]).await;
        assert_eq!(said(&page, "data-goes"), "app");
        assert_eq!(*town.row(BEN).await.version(), AppVersion::Main);
    });
}

/// "It is yours now" is only said to somebody for whom it is true.
#[test]
fn nobody_hears_that_it_is_theirs_before_it_is() {
    play(async {
        let (town, ben) = wished(STEPS).await;
        let page = looks(&town, &ben, APP, "/wish?kept").await;
        assert_eq!(said(&page, "data-state"), "ready");
        let (town, ben) = kept().await;
        let page = looks(&town, &ben, APP, "/wish?kept").await;
        assert_eq!(said(&page, "data-state"), "kept");
    });
}

/// It is there until somebody has read in this browser what became of the wish, and another browser has its own.
#[test]
fn the_dot_goes_away_when_it_was_read() {
    play(async {
        let has_dot = |page: &Shown| !page.all("section.wish[data-news]", "class").is_empty();
        let (town, mut ben) = wished(SCRIPTS).await;
        assert!(has_dot(&looks(&town, &ben, APP, WISH).await));
        let view = town.opens_a_tab(&ben, APP).await.unwrap();
        let read = ben.browser.get(APP, &in_view("/wish?read", &view));
        let read = answer(&town, read).await;
        let cookie = read.headers()["set-cookie"].to_str().unwrap();
        let (cookie, _) = cookie.split_once(';').unwrap();
        let (name, value) = cookie.split_once('=').unwrap();
        let wish = town.made().await[0].id.to_string();
        assert!(!value.contains(&wish) && !value.contains(BEN), "{value}");
        let jar = ben.browser.cookies.get_mut(APP).unwrap();
        jar.insert(name.to_owned(), value.to_owned());
        assert!(!has_dot(&looks(&town, &ben, APP, WISH).await));
        let elsewhere = town.signs_in(BEN).await;
        assert!(has_dot(&looks(&town, &elsewhere, APP, WISH).await));
    });
}

/// The trial was there before the AI went away. A yes and a plain no still work, and no page offers to build.
#[test]
fn without_an_ai_nobody_is_asked_for_words() {
    play(async {
        let (town, ben) = wished(STEPS).await;
        town.starts_with(|ports| ports.ai = None).await;
        let why = looks(&town, &ben, TRY, "/wish?no").await;
        assert!(why.all("textarea", "name").is_empty(), "{}", why.html);
        let page = sends(&town, &ben, (TRY, &why), NO, &[("then", "remove")]).await;
        assert_eq!(said(&page, "data-state"), "over");
        let page = looks(&town, &ben, APP, WISH).await;
        assert!(page.all("form", "action").is_empty(), "{}", page.html);
        assert_eq!(*town.row(BEN).await.version(), AppVersion::Main);
        assert_eq!(town.made().await[0].state, WishState::Refused);
    });
}

/// The ID on `manage` is for the same yes of the same person in the same session, and it stands on another address. The one of
/// an older strip is for another wish. Neither counts here, and beside them the right one does.
#[test]
fn an_id_from_another_address_or_an_older_wish_is_worth_nothing() {
    play(async {
        let (town, mut ben) = wished(STEPS).await;
        let id = |page: &Shown| {
            let fields = fields(page, "/trial/yes", None);
            let found = fields.into_iter().find(|(name, _)| name == FORM_ID);
            found.unwrap().1
        };
        let old = id(&looks(&town, &ben, TRY, WISH).await);
        let why = looks(&town, &ben, TRY, "/wish?no").await;
        sends(&town, &ben, (TRY, &why), NO, &[("then", "remove")]).await;
        let page = looks(&town, &ben, APP, WISH).await;
        sends(&town, &ben, (APP, &page), WISH, &[(WORDS, CLOCK)]).await;
        town.builds().await;

        let strip = looks(&town, &ben, TRY, WISH).await;
        let elsewhere = id(&ben.opens("/trial/yes").await);
        let clock = town.made().await[1].id.to_string();
        let before = town.rows().await;
        for wrong in [&old, &elsewhere] {
            let change = [(FORM_ID, wrong.as_str()), (VERSION, clock.as_str())];
            let page = sends(&town, &ben, (TRY, &strip), "/trial/yes", &change).await;
            assert_eq!(page.status, 403, "{}", page.text());
            assert_eq!(town.rows().await, before);
        }
        let page = sends(&town, &ben, (TRY, &strip), "/trial/yes", &[]).await;
        assert_eq!(said(&page, "data-state"), "kept");
    });
}

/// The first step is the question, and only a no of the AI says that an AI judged the words (spec 11).
#[test]
fn the_panel_says_when_we_look_at_the_words_and_who_judged_them() {
    play(async {
        let now =
            |step| format!("aria-current=\"step\"><span aria-hidden=\"true\"></span>{step}</li>");
        let town = Town::new().await;
        town.porter.okay.hold(true);
        town.porter.turns.hold(true);
        let ben = town.signs_in(BEN).await;
        let page = looks(&town, &ben, APP, WISH).await;
        sends(&town, &ben, (APP, &page), WISH, &[(WORDS, STEPS)]).await;
        let works = town.works();
        settle().await;
        let page = looks(&town, &ben, APP, WISH).await;
        assert_eq!(said(&page, "data-state"), "working");
        assert!(
            page.html.contains(&now("Checking your wish")),
            "{}",
            page.html
        );

        town.porter.okay.hold(false);
        settle().await;
        let page = looks(&town, &ben, APP, WISH).await;
        assert!(page.html.contains(&now("Building")), "{}", page.html);
        assert!(page.text().contains("We checked what your wish is for"));
        drop(works);
        town.porter.turns.hold(false);

        let judged = "An AI judged your words, and it can be wrong.";
        for (words, is_judged) in [(NOT_OKAY[0].1, true), (SCRIPTS, false)] {
            let (town, ben) = wished(words).await;
            let page = looks(&town, &ben, APP, WISH).await;
            assert_eq!(said(&page, "data-state"), "no");
            assert_eq!(page.text().contains(judged), is_judged, "{}", page.text());
            assert_eq!(typed(&page), words);
        }
    });
}

/// Another version is tried by now, and our script would open the page anew for that. Then the words would be gone.
#[test]
fn what_somebody_typed_on_an_old_page_is_still_there() {
    play(async {
        let (town, ben) = wished(STEPS).await;
        let old = looks(&town, &ben, TRY, "/wish?no").await;
        sends(&town, &ben, (TRY, &old), NO, &[("then", "remove")]).await;
        let page = looks(&town, &ben, APP, WISH).await;
        sends(&town, &ben, (APP, &page), WISH, &[(WORDS, CLOCK)]).await;
        town.builds().await;
        let before = town.rows().await;
        let again = [("because", "Bigger, please."), ("then", "again")];
        let page = sends(&town, &ben, (TRY, &old), NO, &again).await;
        assert_eq!(said(&page, "data-state"), "stale", "{}", page.text());
        assert_eq!(said(&page, "data-goes"), "");
        assert_eq!(typed(&page), "Bigger, please.");
        assert_eq!(town.rows().await, before);
    });
}

const FIRST_PAGE: &str = "New on the first page: ";
const LOOK_AROUND: &str = "Look around, then decide.";

/// The widget takes the place of the bar that says it, so the strip says it too. Red when it is off: nobody hears where their
/// change is. The name comes from the AI's test and not from the page, and it is only a short text.
#[test]
fn the_strip_says_where_the_change_is_if_the_test_has_proved_it() {
    play(async {
        let nasty: String = link_of(NASTY_LINK).chars().take(60).collect();
        let nasty = escape(&nasty);
        for (words, says) in [
            (NOTES, format!("{FIRST_PAGE}\"<bdi>My notes</bdi>\".")),
            (NASTY_LINK, format!("{FIRST_PAGE}\"<bdi>{nasty}…</bdi>\".")),
            // Its test opens the new page by its address, so nobody knows a link.
            (STEPS, LOOK_AROUND.to_owned()),
        ] {
            let (town, ben) = wished(words).await;
            let strip = looks(&town, &ben, TRY, WISH).await;
            assert_eq!(said(&strip, "data-state"), "trying");
            let text = strip.text();
            assert!(strip.html.contains(&says), "{says} in {}", strip.html);
            let both = [FIRST_PAGE, LOOK_AROUND].map(|one| text.contains(one));
            assert_ne!(both[0], both[1], "{text}");
        }
    });
}

/// The version can't start, and the normal app stands beside the strip. Nothing is new there.
#[test]
fn the_strip_promises_nothing_new_beside_the_normal_app() {
    play(async {
        let (town, ben) = wished(NOTES).await;
        let wish = town.made().await[0].id.clone();
        town.stage()
            .change_version(wish.as_str(), |row| row.cannot_start = true)
            .await;
        let strip = looks(&town, &ben, TRY, WISH).await;
        assert_eq!(said(&strip, "data-state"), "trying");
        for one in [FIRST_PAGE, LOOK_AROUND] {
            assert!(!strip.text().contains(one), "{}", strip.text());
        }
    });
}

/// After a yes we name one way back, and it has to be there: this button, and this line in what it opens.
#[test]
fn the_way_back_is_where_we_say_it_is() {
    play(async {
        let (town, ben) = kept().await;
        let page = looks(&town, &ben, APP, "/wish?kept").await;
        let says =
            "You can go back at any time: press \"Make a wish\" and choose \"The normal app\".";
        assert!(page.text().contains(says), "{}", page.text());
        assert_eq!(said(&page, "data-button"), "Make a wish");
        let page = looks(&town, &ben, APP, WISH).await;
        assert_eq!(said(&page, "data-button"), "Make a wish");
        let to = page.all("form[action=\"/use\"] input[name=\"version\"]", "value");
        assert_eq!(to, ["main"], "{}", page.html);
        assert!(page.text().contains("The normal app"), "{}", page.text());
        sends(&town, &ben, (APP, &page), "/use", &[]).await;
        assert_eq!(*town.row(BEN).await.version(), AppVersion::Main);
    });
}
