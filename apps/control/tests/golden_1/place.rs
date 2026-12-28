//! "Show us the place" by a list (spec 12, part 2a): the names of the page that is open, and what the AI hears of it.

use crate::after_an_update;
use crate::app::{ONCE, SECRET, TASKS};
use crate::author::{Author, WISH};
use crate::browser::Page;
use crate::town::{Person, Story, Town, at};
use crate::widget::state;
use crate::{BEN, ZOE};
use scraper::{Html, Selector};
use std::time::Duration;
use tokio::time::sleep;
use yours_testkit::updates::FakeReleases;

const SHOWS: &str = "Show us the place";
pub const LINE: &str = "At \"Deadline\" on the page \"Assignments\"";

async fn story(home: &'static str, releases: FakeReleases) -> Town {
    let author = Author::new(Duration::from_secs(25));
    let story = Story {
        author,
        home,
        releases,
    };
    Town::of(story).await
}

/// Everybody has the app with names that we know.
pub async fn town() -> Town {
    story(TASKS, FakeReleases::default()).await
}

/// What our script asks for with the app in this frame.
pub async fn panel(who: &mut Person, inside: &Page, more: &str) -> Page {
    let view = inside.host.split('.').next().unwrap();
    let path = format!("/wish?view={view}{more}");
    who.browser.opens(&at("app", &path)).await
}

/// The way through the panel, with part 2b or without it.
async fn opens_the_list(who: &mut Person, inside: &Page) -> Page {
    let write = panel(who, inside, "").await;
    let page = who.browser.follows(&write, SHOWS).await;
    match state(&page).as_str() {
        "point" => who.browser.follows(&page, "Choose from a list").await,
        _ => page,
    }
}

fn names(page: &Page) -> Vec<String> {
    let parsed = Html::parse_document(&page.html);
    let links = Selector::parse("section.wish a[href*=\"place=\"]").unwrap();
    let texts = parsed.select(&links).map(|link| link.text().collect());
    texts.map(|text: String| text.trim().to_owned()).collect()
}

pub fn problems(page: &Page) -> usize {
    let parsed = Html::parse_document(&page.html);
    let problem = Selector::parse("section.wish .problem").unwrap();
    parsed.select(&problem).count()
}

/// Every question to the AI, as soon as the one for the test of the wish is among them.
async fn questions(town: &Town) -> Vec<String> {
    for _ in 0..100 {
        let asked = town.author.model.asked();
        if asked.iter().any(|one| one.prompt == "wish-check") {
            return asked.into_iter().map(|one| one.input).collect();
        }
        sleep(Duration::from_secs(10)).await;
    }
    panic!("nobody asked the AI for a test");
}

/// They send the wish from this note. Our line stands in front of it, and nothing else of the page went along. Without the
/// rule that only a name goes along, this is red.
pub async fn sends_with_the_line(town: &Town, who: &mut Person, note: &Page) {
    assert_eq!(state(note), "note");
    assert!(note.text().contains(LINE), "{}", note.text());
    who.browser.presses(note, "Send", &[("words", WISH)]).await;
    let words = format!("{LINE}\n{WISH}");
    assert_eq!(town.wish().await.words.as_str(), words);
    let asked = questions(town).await;
    assert!(asked.iter().any(|input| input.contains(&words)));
    for input in asked {
        for secret in SECRET {
            assert!(!input.contains(secret), "{secret} in {input}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_name_from_the_list_stands_in_front_of_the_wish() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    // The message is on the page, or the test of the question would say nothing.
    for secret in SECRET {
        assert!(inside.text().contains(secret), "{}", inside.text());
    }
    let before = (town.rows().await, town.asked_for().len());
    let list = opens_the_list(&mut ben, &inside).await;
    assert_eq!(state(&list), "list");
    // Each once and in the order of the page. The title of a task is no name.
    assert_eq!(names(&list), ["Assignments", "Messages", "Deadline"]);
    // We asked for the page once more, and nothing has changed.
    let asked = town.asked_for().split_off(before.1);
    assert!(asked.iter().any(|one| one == "Get /"), "{asked:?}");
    assert!(asked.iter().all(|one| one.starts_with("Get ")), "{asked:?}");
    let note = ben.browser.follows(&list, "Deadline").await;
    assert_eq!(town.rows().await, before.0);
    sends_with_the_line(&town, &mut ben, &note).await;
}

/// Stored answers of the AI stay valid only then.
#[tokio::test(start_paused = true)]
async fn without_a_place_the_words_stay_to_the_letter() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    opens_the_list(&mut ben, &inside).await;
    let write = panel(&mut ben, &inside, "").await;
    assert_eq!(state(&write), "write");
    ben.browser
        .presses(&write, "Send", &[("words", WISH)])
        .await;
    assert_eq!(town.wish().await.words.as_str(), WISH);
}

/// Red when it is off: then a text of the page is in front of the wish, and the AI hears it.
#[tokio::test(start_paused = true)]
async fn only_a_name_of_our_list_is_a_place() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    let list = opens_the_list(&mut ben, &inside).await;
    let note = ben.browser.follows(&list, "Deadline").await;
    let (action, right) = note.form("Send", &[("words", WISH)]);
    for (field, value) in [
        ("place", "Compare two leaves"),
        ("place", "Dear Ana Mara"),
        ("place", "deadline"),
        ("place", "Deadline\" on the page \"Messages"),
        ("page", "Compare two leaves"),
    ] {
        let mut fields = right.clone();
        let found = fields.iter_mut().find(|(name, _)| name == field);
        value.clone_into(&mut found.unwrap().1);
        let answer = ben.browser.sends(&note, &action, &fields).await;
        assert_eq!(
            (answer.status, problems(&answer)),
            (409, 1),
            "{field} {value}"
        );
        // Nobody types it again.
        assert!(answer.html.contains(WISH), "{}", answer.html);
        assert_eq!(town.rows().await.versions, [], "{field} {value}");
    }
    let path = "&place=Compare%20two%20leaves&page=Assignments";
    let page = panel(&mut ben, &inside, path).await;
    assert_ne!(state(&page), "note");
    // The form is right in everything else.
    ben.browser.sends(&note, &action, &right).await;
    assert!(town.wish().await.words.as_str().starts_with(LINE));
}

#[tokio::test(start_paused = true)]
async fn the_list_is_of_the_page_that_is_open() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    let messages = ben.browser.follows(&inside, "Messages").await;
    let there = ["Messages", "Work", "Send message"];
    // A browser asks for the style right after the page, and that is no page that somebody opened.
    let style = format!("http://{}/app.css", messages.host);
    assert_eq!(ben.browser.opens(&style).await.status, 200);
    assert_eq!(names(&opens_the_list(&mut ben, &messages).await), there);

    // The answer to a form can't be asked for once more: that would send the form again.
    let typed = [("text", "hello")];
    let answer = ben.browser.presses(&messages, "Send message", &typed).await;
    assert_eq!(
        (answer.status, answer.heading().as_str()),
        (200, "Messages")
    );
    let before = town.asked_for();
    let write = panel(&mut ben, &messages, "").await;
    assert!(!write.has_link(SHOWS), "{}", write.text());
    panel(&mut ben, &messages, "&list").await;
    assert_eq!(town.asked_for(), before);

    let first = format!("http://{}/", inside.host);
    let inside = ben.browser.opens(&first).await;
    let list = opens_the_list(&mut ben, &inside).await;
    assert_eq!(names(&list), ["Assignments", "Messages", "Deadline"]);
}

/// A label has another text since the update.
#[tokio::test(start_paused = true)]
async fn the_names_are_those_of_today() {
    let town = story(after_an_update::HOME, after_an_update::renamed()).await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    let list = opens_the_list(&mut ben, &inside).await;
    let today = ["New assignment", after_an_update::NEW, "Set assignment"];
    assert_eq!(names(&list), today);
    // The page is called "Home", and that is no name that we know.
    let note = ben.browser.follows(&list, after_an_update::NEW).await;
    let line = format!("At \"{}\"", after_an_update::NEW);
    assert!(note.text().contains(&line), "{}", note.text());
    assert!(!note.text().contains("on the page"), "{}", note.text());
    let old = format!("&place={}", after_an_update::OLD);
    assert_ne!(state(&panel(&mut ben, &inside, &old).await), "note");
}

/// Red when it is off: whoever knows the address of a frame would read what stands on its page.
#[tokio::test(start_paused = true)]
async fn nobody_points_at_the_page_of_somebody_else() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    let before = town.asked_for();
    // Another person, and the same one in another browser.
    for name in [ZOE, BEN] {
        let mut other = town.signs_in(name).await;
        let before = town.asked_for();
        for way in ["", "&list", "&point", "&pointed"] {
            let page = panel(&mut other, &inside, way).await;
            assert_eq!(state(&page), "stale", "{way}");
            assert!(!page.has_link(SHOWS) && names(&page).is_empty(), "{way}");
            assert_eq!(town.asked_for(), before, "{way}");
        }
    }
    assert!(town.asked_for().starts_with(&before));
    let list = opens_the_list(&mut ben, &inside).await;
    assert_eq!(names(&list).len(), 3);
}

#[tokio::test(start_paused = true)]
async fn if_the_page_doesnt_come_again_the_field_is_still_there() {
    let town = town().await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    let once = format!("http://{}{ONCE}", inside.host);
    let inside = ben.browser.opens(&once).await;
    assert_eq!(
        (inside.status, inside.heading().as_str()),
        (200, "Assignments")
    );
    let page = panel(&mut ben, &inside, "&list").await;
    assert_eq!((state(&page).as_str(), problems(&page)), ("write", 1));
    ben.browser.presses(&page, "Send", &[("words", WISH)]).await;
    assert_eq!(town.wish().await.words.as_str(), WISH);
}
