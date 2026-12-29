//! Golden path 1 with code that breaks a page. The app, the visits and the check runner are the real ones here, so this is the
//! whole way from the status that the app sends to what the AI and the person hear.

use crate::app::{HOME, THROWS};
use crate::author::Author;
use crate::town::{Story, Town};
use serde_json::json;
use std::time::Duration;
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::updates::FakeReleases;

/// The wish takes "Your tasks" away, so its test only says what is not there.
fn check() -> String {
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [
            { "open": "/" },
            { "expect_absent": { "target": { "page": true }, "text": "Your tasks" } },
        ] }],
    });
    json!({ "says": "The test looks if the line is gone.", "check": check }).to_string()
}

fn puts(text: &str) -> String {
    format!(
        "CHANGE 1\nFILE pages/home.php\nSEARCH\n<p>Your tasks</p>\nREPLACE\n{text}\nEND\nDONE\n"
    )
}

#[tokio::test(start_paused = true)]
async fn a_version_that_breaks_the_page_is_not_offered() {
    let model = FakeModel::new(vec![
        Recording::okay(),
        Recording::new("wish-check", &check()),
        Recording::new("wish-code", &puts(THROWS)),
        Recording::new("wish-code", &puts("<p>Welcome</p>")).on_try(2),
    ]);
    let author = Author {
        model,
        takes: Duration::from_secs(25),
    };
    let town = Town::of(Story {
        author,
        home: HOME,
        releases: FakeReleases::default(),
    });
    let town = town.await;
    let mut ben = town.signs_in(super::BEN).await;
    let ready = super::wishes(&mut ben).await;
    let trial = ben.browser.follows(&ready, "Try it").await;
    let inside = ben.browser.looks_into(&trial).await;
    assert!(inside.text().contains("Welcome"), "{}", inside.text());

    let asked = town.author.model.asked();
    let prompts: Vec<_> = asked.iter().map(|one| one.prompt.as_str()).collect();
    assert_eq!(
        prompts,
        [
            "wish-okay",
            "wish-check",
            "wish-code",
            "wish-code",
            "wish-cards"
        ]
    );
    // The AI hears that the page broke, and not only that a text would still be there.
    let again = &asked[3].input;
    for heard in ["expect_absent", "\"status\":502", "Page unavailable"] {
        assert!(again.contains(heard), "{heard}: {again}");
    }
}
