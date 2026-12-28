//! "Show us the place" by a click (spec 12, part 2b): the second frame, and who hears of it. What stands in the copy is
//! tested in `crates/pages`, and that a click arrives in a browser in `evidence/browser/point.js` and `widget.js`.

use crate::app::{SECRET, STYLE};
use crate::browser::Page;
use crate::place::{panel, sends_with_the_line, town};
use crate::town::{Person, Town, at};
use crate::widget::{said, state};
use crate::{BEN, ZOE};
use scraper::{Html, Selector};
use std::collections::BTreeMap;

const NO_NAME: &str = "We don't know a name for this place.";

/// The address of the second frame. Our policy names it from the beginning, beside those of the app.
#[track_caller]
fn address(ours: &Page) -> String {
    let page = Html::parse_document(&ours.html);
    let point = Selector::parse("[data-point]").unwrap();
    let all = page
        .select(&point)
        .map(|one| one.attr("data-point").unwrap());
    let all: Vec<_> = all.collect();
    assert_eq!(
        all.len(),
        1,
        "no address for the second frame at {}",
        ours.host
    );
    let named = directives(ours)["frame-src"].clone();
    let named: Vec<_> = named.split(' ').collect();
    assert!(named.contains(&all[0]), "{named:?}");
    for one in named {
        let label = one.strip_prefix("http://").unwrap().split('.').next();
        let is_random =
            |label: &str| label.len() == 32 && label.bytes().all(|b| b.is_ascii_hexdigit());
        assert!(label.is_some_and(is_random), "{one}");
    }
    all[0].to_owned()
}

fn directives(page: &Page) -> BTreeMap<String, String> {
    let parts = page.policy.split(';').map(str::trim);
    let parts = parts.map(|part| part.split_once(' ').unwrap_or((part, "")));
    parts
        .map(|(name, words)| (name.to_owned(), words.to_owned()))
        .collect()
}

/// Where the link leads whose text begins so. `None`: there is none.
fn place(copy: &Page, name: &str) -> Option<String> {
    let page = Html::parse_document(&copy.html);
    let links = Selector::parse("a[href^=\"/place/\"]").unwrap();
    let mut links = page.select(&links);
    let link = links.find(|link| link.text().collect::<String>().trim().starts_with(name))?;
    let to = link.attr("href").unwrap().split('#').next().unwrap();
    Some(to.to_owned())
}

/// The address of the second frame, the code for it, and the page in the app's frame.
struct Pointing {
    /// How much the version had been asked for before "Show us the place".
    asked: usize,
    at: String,
    code: String,
    inside: Page,
}

async fn points(town: &Town, who: &mut Person) -> Pointing {
    let (ours, inside) = who.opens_the_app().await;
    let at = address(&ours);
    let asked = town.asked_for().len();
    let code = code(who, &inside).await;
    Pointing {
        asked,
        at,
        code,
        inside,
    }
}

async fn code(who: &mut Person, inside: &Page) -> String {
    let write = panel(who, inside, "").await;
    let page = who.browser.follows(&write, "Show us the place").await;
    assert_eq!(state(&page), "point");
    said(&page, "data-code").unwrap()
}

impl Pointing {
    async fn enters(&self, who: &mut Person) -> Page {
        self.enters_with(who, &self.code).await
    }

    async fn enters_with(&self, who: &mut Person, code: &str) -> Page {
        let enter = format!("{}/_enter?code={code}", self.at);
        who.browser.opens(&enter).await
    }

    async fn opens(&self, who: &mut Person, path: &str) -> Page {
        who.browser.opens(&format!("{}{path}", self.at)).await
    }
}

#[tokio::test(start_paused = true)]
async fn a_click_on_a_name_opens_the_note() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let pointing = points(&town, &mut ben).await;
    let before = town.rows().await;
    let copy = pointing.enters(&mut ben).await;
    assert_eq!(copy.status, 200);
    // It looks like the page that is open.
    assert!(copy.text().contains(SECRET[0]), "{}", copy.text());
    assert!(copy.html.contains(STYLE), "{}", copy.html);
    // Nothing is chosen yet, and the script gets no second code.
    let page = panel(&mut ben, &pointing.inside, "&pointed").await;
    assert_eq!(
        (state(&page).as_str(), said(&page, "data-code")),
        ("point", None)
    );

    let deadline = place(&copy, "Deadline").unwrap();
    let clicked = pointing.opens(&mut ben, &deadline).await;
    let ring = Selector::parse("a.here#here").unwrap();
    let parsed = Html::parse_document(&clicked.html);
    assert_eq!(parsed.select(&ring).count(), 1, "{}", clicked.html);
    let note = panel(&mut ben, &pointing.inside, "&pointed").await;
    // One question for the page and one for its style, in the whole pointing. And a click changes nothing.
    let mut asked = town.asked_for().split_off(pointing.asked);
    asked.sort();
    assert_eq!(asked, ["Get /", "Get /app.css"]);
    assert_eq!(town.rows().await, before);
    sends_with_the_line(&town, &mut ben, &note).await;
}

/// Red when it is off: a style file or a link of a hostile page would tell the version what somebody clicks.
#[tokio::test(start_paused = true)]
async fn nothing_at_that_address_reaches_the_version() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let pointing = points(&town, &mut ben).await;
    let copy = pointing.enters(&mut ben).await;
    let before = town.asked_for();
    for path in [
        "/messages",
        "/app.css",
        "/assignment",
        "/place/99",
        "/place/-1",
        "/place/0/x",
        "/place/",
        "/place/Deadline",
        "/health",
    ] {
        let page = pointing.opens(&mut ben, path).await;
        assert_eq!(page.status, 404, "{path}");
        assert!(page.text().contains(NO_NAME), "{path}: {}", page.text());
        assert_eq!(directives(&page), directives(&copy), "{path}");
    }
    let sent = [("text".to_owned(), "hello".to_owned())];
    for path in ["/", "/messages", "/place/0"] {
        let page = ben.browser.sends(&copy, path, &sent).await;
        assert!(page.status >= 400, "{path}: {}", page.status);
    }
    assert_eq!(pointing.opens(&mut ben, "/").await.status, 200);
    assert_eq!(town.asked_for(), before);
    let page = panel(&mut ben, &pointing.inside, "&pointed").await;
    assert_eq!(state(&page), "point", "something was chosen");
}

/// No script, no form, no other address, and only our page may be around it.
#[tokio::test(start_paused = true)]
async fn the_copy_is_as_closed_as_the_app() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let pointing = points(&town, &mut ben).await;
    let copy = pointing.enters(&mut ben).await;
    let policy = directives(&copy);
    let ours = at("app", "");
    for (name, words) in [
        ("default-src", "'none'"),
        ("form-action", "'none'"),
        ("base-uri", "'none'"),
        ("frame-ancestors", ours.as_str()),
        ("sandbox", "allow-same-origin"),
        // A star or an address here, and an `@import` in the version's own style file would tell somebody of the pointing.
        ("style-src", "'unsafe-inline'"),
    ] {
        assert_eq!(policy.get(name).map(String::as_str), Some(words), "{name}");
    }
    assert_eq!(policy.len(), 6, "{policy:?}");
}

#[tokio::test(start_paused = true)]
async fn only_the_code_of_this_pointing_opens_the_copy() {
    let town = town().await;
    let (mut ben, mut zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
    let pointing = points(&town, &mut ben).await;
    let is_closed = |page: &Page| {
        assert!(page.status >= 400, "{}", page.status);
        assert!(!page.text().contains(SECRET[0]), "{}", page.text());
    };
    is_closed(&pointing.enters_with(&mut zoe, &"0".repeat(32)).await);
    is_closed(&pointing.opens(&mut zoe, "/").await);
    let copy = pointing.enters(&mut ben).await;
    assert_eq!(copy.status, 200);
    let deadline = place(&copy, "Deadline").unwrap();
    pointing.opens(&mut ben, &deadline).await;
    // The code works once, also for whoever has read it. And without the cookie nothing opens.
    is_closed(&pointing.enters(&mut zoe).await);
    is_closed(&pointing.opens(&mut zoe, "/").await);
    is_closed(&pointing.opens(&mut zoe, &deadline).await);

    // They point again: what was chosen before is gone, and so is a code that nobody used.
    let unused = code(&mut ben, &pointing.inside).await;
    let next = code(&mut ben, &pointing.inside).await;
    let page = panel(&mut ben, &pointing.inside, "&pointed").await;
    assert_eq!(state(&page), "point");
    is_closed(&pointing.enters_with(&mut ben, &unused).await);
    let copy = pointing.enters_with(&mut ben, &next).await;
    assert_eq!(copy.status, 200);
}

/// Ten minutes are a starting value. After them we have no page of theirs in our memory any more.
#[tokio::test(start_paused = true)]
async fn the_copy_is_gone_after_a_while() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let pointing = points(&town, &mut ben).await;
    let copy = pointing.enters(&mut ben).await;
    let deadline = place(&copy, "Deadline").unwrap();
    town.clock.pass(9 * 60);
    assert_eq!(pointing.opens(&mut ben, &deadline).await.status, 200);
    town.clock.pass(60);
    for path in ["/", &deadline] {
        let page = pointing.opens(&mut ben, path).await;
        assert!(page.status >= 400, "{path}: {}", page.status);
        assert!(!page.text().contains(SECRET[0]), "{}", page.text());
    }
    let page = panel(&mut ben, &pointing.inside, "&pointed").await;
    assert_eq!(state(&page), "write");
    // And they can point again.
    let next = code(&mut ben, &pointing.inside).await;
    assert_eq!(pointing.enters_with(&mut ben, &next).await.status, 200);
}

/// On `try` there is nothing to point at: the wish is made already.
#[tokio::test(start_paused = true)]
async fn only_the_page_around_ones_own_app_has_a_second_address() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (ours, _) = ben.opens_the_app().await;
    let first = address(&ours);
    // Each page of ours has another one.
    let (ours, _) = ben.opens_the_app().await;
    assert_ne!(address(&ours), first);
    let elsewhere = ben.browser.opens(&at("manage", "/")).await;
    assert!(!elsewhere.html.contains("data-point"));
}
