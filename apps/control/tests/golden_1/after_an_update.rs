//! Golden path 1 on a release that has given a label of the app another text.
//!
//! The check runner here is the real one. It knows only the names of the first release, and refuses every other one that a
//! test doesn't declare.

use crate::author::Author;
use crate::browser::Page;
use crate::town::{Story, Town};
use serde_json::json;
use std::time::Duration;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ports::updates::NewRelease;
use yours_testkit::build::{label_rename, release};
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::updates::FakeReleases;

/// `contracts/check/app-names.json` has the first one, and release 2 calls that field the second.
pub const OLD: &str = "Deadline";
pub const NEW: &str = "Due date and time";

/// The start page has the form of release 2.
pub const HOME: &str = r#"<h1>Home</h1>
<section><h2>New assignment</h2>
<form method="post" action="/"><input type="hidden" name="_form_id" value="{form}">
<label>Due date and time <input name="due"></label><button>Set assignment</button></form></section>
"#;

/// Right code for the wish. The form stays as it is.
const CODE: &str = "CHANGE 1
FILE pages/home.php
SEARCH
<h1>Home</h1>
REPLACE
<h1>Home</h1>
<p>Two on one day</p>
END
DONE
";

/// The test sets a task. It declares no label, because the question says that the app has this one.
fn check(label: &str) -> String {
    let due = json!({ "label": label, "value": "2027-01-20T16:00" });
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [
            { "open": "/" },
            { "submit": { "form": { "heading": "New assignment" }, "fields": [due] } },
            { "expect_text": { "target": { "page": true }, "contains": "Two on one day" } },
        ] }],
    });
    json!({ "says": "The test sets a task.", "check": check }).to_string()
}

/// Release 1 with the list of release 2, because the stage has only one.
pub fn renamed() -> FakeReleases {
    let releases = FakeReleases::default();
    let image = format!("small-app@sha256:{}", "c".repeat(64));
    releases.add(NewRelease {
        id: release("release-1"),
        previous: Some(release("release-0")),
        app: AppSource::Image {
            reference: ImageRef::new(image).unwrap(),
        },
        migrations: vec![],
        owner_checks: vec![],
        contract: 1.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![label_rename(OLD, NEW)],
        endless_pages: [].into(),
    });
    releases
}

/// 1. The first test looks for the label as it was before the update. It is written again, and nothing has run.
/// 2. The second one has the label of today and doesn't declare it. It runs and is locked, and right code passes it.
#[tokio::test(start_paused = true)]
async fn a_wish_after_an_update_is_tested_with_the_labels_of_today() {
    let model = FakeModel::new(vec![
        Recording::okay(),
        Recording::new("wish-check", &check(OLD)),
        Recording::new("wish-check", &check(NEW)).on_try(2),
        Recording::new("wish-code", CODE),
    ]);
    let author = Author {
        model,
        takes: Duration::from_secs(25),
    };
    let town = Town::of(Story {
        author,
        home: HOME,
        releases: renamed(),
    });
    let town = town.await;
    let mut ben = town.signs_in(super::BEN).await;
    let ready = super::wishes(&mut ben).await;
    let trial = ben.browser.follows(&ready, "Try it").await;
    let inside: Page = ben.browser.looks_into(&trial).await;
    assert!(
        inside.text().contains("Two on one day"),
        "{}",
        inside.text()
    );

    let asked = town.author.model.asked();
    let prompts: Vec<_> = asked.iter().map(|one| one.prompt.as_str()).collect();
    assert_eq!(
        prompts,
        [
            "wish-okay",
            "wish-check",
            "wish-check",
            "wish-code",
            "wish-cards"
        ]
    );
    let why = format!("The app calls it \"{NEW}\" now.");
    assert!(asked[2].input.contains(&why), "{}", asked[2].input);
}
