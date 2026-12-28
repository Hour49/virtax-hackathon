//! Golden path 1 through the widget alone (spec 12): the person never leaves the app for a page of `manage`. What our
//! script does in a browser is in `evidence/browser/widget.js`. Here is all that the server answers to it.

use crate::author::WISH;
use crate::browser::Page;
use crate::town::{Person, Town, at};
use crate::{BEN, ZOE, has_only_the_normal_app, is_the_normal_app, uses};
use scraper::{Html, Selector};
use std::time::Duration;
use tokio::time::sleep;
use yours_core::serves::AppVersion;
use yours_core::version::WishState;

const WRONG: &str = "Write the date too.";

/// An attribute of the piece. `None`: it hasn't got it.
#[track_caller]
pub fn said(page: &Page, name: &str) -> Option<String> {
    let parsed = Html::parse_document(&page.html);
    let piece = Selector::parse("section.wish").unwrap();
    let all: Vec<_> = parsed.select(&piece).collect();
    let at = format!("{}{} ({})", page.host, page.path, page.status);
    assert_eq!(all.len(), 1, "no piece of the widget at {at}");
    all[0].attr(name).map(str::to_owned)
}

#[track_caller]
pub fn state(page: &Page) -> String {
    said(page, "data-state").unwrap()
}

/// What our script asks for on `app` or `try`, with the app in this frame.
pub async fn panel(who: &mut Person, address: &str, inside: &Page) -> Page {
    let view = inside.host.split('.').next().unwrap();
    let path = format!("/wish?view={view}");
    who.browser.opens(&at(address, &path)).await
}

/// As our script does it: it asks again as long as the piece says so. Gives every state on the way.
async fn waits(who: &mut Person, inside: &Page, mut page: Page) -> (Vec<String>, Page) {
    let mut states = vec![state(&page)];
    for _ in 0..100 {
        let Some(seconds) = said(&page, "data-again") else {
            return (states, page);
        };
        sleep(Duration::from_secs(seconds.parse().unwrap())).await;
        page = panel(who, "app", inside).await;
        states.push(state(&page));
        states.dedup();
    }
    panic!("it never ends: {states:?}");
}

/// From the first look at the panel to the strip of the trial, and what stands in the frame there.
async fn asks_and_tries(who: &mut Person) -> (Page, Page) {
    let (_, inside) = who.opens_the_app().await;
    let first = panel(who, "app", &inside).await;
    assert_eq!(state(&first), "write");
    let sent = [("words", WISH)];
    let page = who.browser.presses(&first, "Send", &sent).await;
    let (states, ready) = waits(who, &inside, page).await;
    let states: Vec<_> = states.iter().map(String::as_str).collect();
    // The program may begin before the first answer is there.
    assert!(states.ends_with(&["working", "ready"]), "{states:?}");
    assert!(ready.text().contains(WISH), "{}", ready.text());
    let trial = who.browser.follows(&ready, "Try it").await;
    let inside = who.browser.looks_into(&trial).await;
    let strip = panel(who, "try", &inside).await;
    assert_eq!(state(&strip), "trying");
    (inside, strip)
}

#[tokio::test(start_paused = true)]
async fn somebody_asks_tries_and_keeps_without_leaving_the_app() {
    let town = Town::new().await;
    let (mut ben, mut zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
    let (inside, strip) = asks_and_tries(&mut ben).await;
    assert!(inside.has_link("Steps"), "{}", inside.text());
    // Nothing has changed for anybody, and they hear first what a yes changes.
    is_the_normal_app(&ben.opens_the_app().await.1);
    has_only_the_normal_app(&mut zoe).await;
    let text = strip.text();
    let warns = "from then on it can save and send in your name.";
    assert!(text.contains(warns), "{text}");

    let kept = ben.browser.presses(&strip, "Keep it", &[]).await;
    assert_eq!(state(&kept), "kept");
    assert_eq!(said(&kept, "data-goes").as_deref(), Some("app"));
    let wish = town.wish().await;
    assert_eq!(wish.state, WishState::Accepted);
    assert_eq!(uses(&town, "pupil-2").await, AppVersion::Wish(wish.id));
    let (_, inside) = ben.opens_the_app().await;
    assert!(inside.has_link("Steps"), "{}", inside.text());
    let mine = panel(&mut ben, "app", &inside).await;
    assert_eq!(state(&mine), "mine");
    has_only_the_normal_app(&mut zoe).await;
}

#[tokio::test(start_paused = true)]
async fn a_no_with_a_reason_builds_it_again_from_the_persons_own_words() {
    let town = Town::new().await;
    let (mut ben, mut zoe) = (town.signs_in(BEN).await, town.signs_in(ZOE).await);
    let (_, strip) = asks_and_tries(&mut ben).await;
    let why = ben.browser.follows(&strip, "No").await;
    assert_eq!(state(&why), "why");
    let because = [("because", WRONG)];
    let again = "Send, and build it again";
    let page = ben.browser.presses(&why, again, &because).await;
    assert_eq!(said(&page, "data-goes").as_deref(), Some("app"));

    let versions = town.rows().await.versions;
    assert_eq!(versions.len(), 2, "{versions:?}");
    assert_eq!(versions[0].state, WishState::Refused);
    let words = format!("{WISH}\n\nNot like this: {WRONG}");
    assert_eq!(versions[1].words.as_str(), words);
    assert_eq!(versions[1].parent, AppVersion::Main);
    let (_, inside) = ben.opens_the_app().await;
    let page = panel(&mut ben, "app", &inside).await;
    let (_, ready) = waits(&mut ben, &inside, page).await;
    assert_eq!(state(&ready), "ready");
    // Nothing of the trial went along: the AI got the words, and no page.
    let asked = town.author.model.asked();
    let last = asked.iter().rfind(|one| one.prompt == "wish-check");
    assert!(last.unwrap().input.contains(&words));
    has_only_the_normal_app(&mut zoe).await;
}

#[tokio::test(start_paused = true)]
async fn just_remove_it_leaves_the_app_as_it_was() {
    let town = Town::new().await;
    let mut ben = town.signs_in(BEN).await;
    let (_, strip) = asks_and_tries(&mut ben).await;
    let why = ben.browser.follows(&strip, "No").await;
    let over = ben.browser.presses(&why, "Just remove it", &[]).await;
    assert_eq!(state(&over), "over");
    assert_eq!(said(&over, "data-goes").as_deref(), Some("app"));
    assert_eq!(town.wish().await.state, WishState::Refused);
    // Not `has_only_the_normal_app`: whoever has made a wish has another link in the bar.
    let (ours, inside) = ben.opens_the_app().await;
    is_the_normal_app(&inside);
    assert!(ours.text().contains("The normal app"), "{}", ours.text());
}
