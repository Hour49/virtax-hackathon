//! How the pages on `manage` and the app lead to each other.

use crate::browser::{
    APP, MANAGE, NASTY, Ours, Shown, all, assert_harmless, header, selector, text,
};
use crate::deeds::FROM_ELSEWHERE;
use crate::stage::{ANA, play};
use control::frame::{FORM_ID, ManagePage, NORMAL_APP, SIGN_OUT, Says};
use scraper::Html;
use std::num::NonZeroU8;
use std::sync::Arc;
use yours_core::ports::live::Session;
use yours_core::secret::Secret;
use yours_testkit::build::{person, school_time};

const WISHES: &str = "https://manage.yours.test/";

fn session(id: &str) -> Session {
    Session {
        key: Secret::new("0123456789abcdef".repeat(2)),
        person: person(id),
        until: school_time().plus(60),
    }
}

/// Where each link leads, and what it says.
fn links(html: &str) -> Vec<(String, String)> {
    let (page, what) = (Html::parse_document(html), selector("a"));
    let links = page.select(&what);
    let link = links.map(|one| {
        let words = one.text().collect::<String>();
        (one.attr("href").unwrap().to_owned(), words)
    });
    link.collect()
}

fn link(to: &str, words: &str) -> (String, String) {
    (to.to_owned(), words.to_owned())
}

#[test]
fn the_bar_says_who_it_is_and_leads_to_the_other_pages() {
    play(async {
        let ours = Ours::new().await;
        let (wishes, app) = (
            link("/", "My wishes"),
            link("https://app.yours.test/", "Open my app"),
        );
        let bar = |path| ours.frame.manage_bar(&session(ANA), path);
        for path in ["/updates", "/yes", ""] {
            let bar = bar(path);
            assert!(text(&bar).contains("You are Ana Mără"), "{bar}");
            assert_eq!(links(&bar), [wishes.clone(), app.clone()], "{path}");
        }
        // Nobody needs a link to the page that they are on.
        assert_eq!(links(&bar("/")), [app]);
        assert!(text(&bar("/")).contains("You are Ana Mără"));
    });
}

/// For everybody else there are no such pages, so nothing says that there are.
#[test]
fn only_an_owner_has_links_to_the_map_and_to_the_updates() {
    play(async {
        let ours = Ours::with(|settings| settings.owners = vec![person(ANA)]).await;
        let app = || link("https://app.yours.test/", "Open my app");
        let [wishes, map, updates] = [
            ("/", "My wishes"),
            ("/map", "The map"),
            ("/updates", "Updates"),
        ]
        .map(|(to, text)| link(to, text));
        let bar = |who, path| links(&ours.frame.manage_bar(&session(who), path));
        assert_eq!(bar(ANA, "/"), [map.clone(), updates.clone(), app()]);
        assert_eq!(bar(ANA, "/map"), [wishes.clone(), updates.clone(), app()]);
        assert_eq!(bar(ANA, "/updates"), [wishes.clone(), map, app()]);
        assert_eq!(bar("parent-1", "/"), [app()]);
        assert_eq!(bar("parent-1", "/trial/yes"), [wishes, app()]);
    });
}

#[test]
fn a_name_in_the_bar_is_only_a_text() {
    play(async {
        let ours = Ours::new().await;
        let bar = ours.frame.manage_bar(&session("parent-1"), "/updates");
        assert_harmless(&bar);
        assert!(text(&bar).contains(NASTY), "{bar}");
        // A real person who is not in our list of test people.
        let bar = ours.frame.manage_bar(&session("teacher-2"), "/updates");
        assert!(text(&bar).contains("You are teacher-2"), "{bar}");
    });
}

#[test]
fn a_page_with_the_bar_can_still_load_itself_again() {
    play(async {
        let ours = Ours::new().await;
        let bar = ours.frame.manage_bar(&session(ANA), "/");
        assert!(text(&bar).contains("Ana"), "{bar}");
        let page = ManagePage {
            says: Says::Fine,
            title: "Your wish",
            body: format!("{bar}<main>We are building it.</main>"),
            again_after: NonZeroU8::new(5),
        };
        let answer = ours.frame.manage_page(&page);
        assert_eq!(header(&answer, "refresh"), "5");
        // Its only form is the way out. The frame looks for exactly these letters, and otherwise a page with it
        // would never load itself again.
        assert_eq!(all(&bar, "form", "action"), [SIGN_OUT]);
        assert_eq!(all(&bar, "form", "method"), ["post"]);
        for (at, _) in bar.match_indices("<input") {
            assert!(bar[at..].starts_with("<input type=\"hidden\" "), "{bar}");
        }
        assert!(text(&bar).ends_with("Sign out"), "{bar}");
    });
}

/// On our own computers it is `http`, with a port.
#[test]
fn the_addresses_have_the_scheme_and_the_port_that_a_browser_sees() {
    play(async {
        for (scheme, host) in [("https", "yours.test"), ("http", "localhost:8080")] {
            let ours = Ours::with(|settings| {
                settings.scheme = scheme.to_owned();
                settings.host = host.to_owned();
            })
            .await;
            let (app, trial) = (ours.frame.app_address(), ours.frame.try_address());
            assert_eq!(app, format!("{scheme}://app.{host}/"));
            assert_eq!(trial, format!("{scheme}://try.{host}/"));
            let bar = ours.frame.manage_bar(&session(ANA), "/");
            assert_eq!(links(&bar), [link(&app, "Open my app")]);
        }
    });
}

/// The rest of `is_deed` is not asked: the session may have ended while somebody was typing.
#[test]
fn a_form_from_manage_is_known_without_its_id() {
    play(async {
        let ours = Ours::new().await;
        let browser = ours.browser();
        for fields in [&[][..], &[(FORM_ID, "wrong"), ("words", "my wish")]] {
            let request = browser.post(MANAGE, "/wish", fields);
            assert!(ours.frame.is_from_manage(&request), "{fields:?}");
            for (name, change) in FROM_ELSEWHERE {
                let mut request = browser.post(MANAGE, "/wish", fields);
                change(&mut request);
                assert!(!ours.frame.is_from_manage(&request), "{name}");
            }
        }
    });
}

fn wishes(page: &Shown) -> usize {
    let links = links(&page.html).into_iter();
    links
        .filter(|one| *one == link(WISHES, "My wishes"))
        .count()
}

#[test]
fn everybody_who_is_signed_in_finds_their_wishes_beside_the_app() {
    play(async {
        let ours: Arc<Ours> = Ours::new().await;
        ours.stage.moves_to(ANA, "steps").await;
        // One with a version, and one who has none yet.
        for name in [ANA, "pupil-2"] {
            let mut browser = ours.browser();
            let first = browser.open(APP, "/").await;
            assert_eq!(wishes(&first), 0, "nobody is signed in yet");
            assert_eq!(wishes(&browser.signs_in(name).await), 1, "{name}");
            let normal = browser.open(APP, NORMAL_APP).await;
            assert_eq!(wishes(&normal), 1, "{name}, around the normal app");
        }
    });
}
