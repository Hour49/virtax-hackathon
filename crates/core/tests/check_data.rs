//! Which checks of the owner other people's data can disturb (spec 05, "Which data a test has"). The steps say it, and
//! no mark that somebody sets by hand.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use yours_core::formats::check::{Action, Check, Step};

fn check(scenes: &[Value]) -> Check {
    let scenes: Vec<_> = scenes
        .iter()
        .map(|steps| json!({ "as": "pupil-1", "steps": steps }))
        .collect();
    let check = json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": scenes,
    });
    serde_json::from_value(check).unwrap()
}

/// Whatever others save, these stay true: nobody can change or delete what was there. A label belongs to a field of the
/// app, so nobody can write a second one.
fn reads() -> [Value; 8] {
    let page = json!({ "page": true });
    [
        json!({ "open": "/messages" }),
        json!({ "follow": { "data_id": "message-1" } }),
        json!({ "expect_status": 200 }),
        json!({ "expect_text": { "target": page, "contains": "Hello" } }),
        json!({ "expect_text": { "target": { "data_id": "message-1" }, "contains": "Hello" } }),
        json!({ "expect_text": { "target": { "label": "Message" }, "contains": "Hello" } }),
        json!({ "expect_field": { "label": "Message", "value": "" } }),
        json!({ "expect_record": { "record": "done", "parameters": {}, "equals": true } }),
    ]
}

/// A new message or task of somebody can make each of them fail, or a limit that somebody has used up. The title of a
/// task is a link and a heading, so a second one can fit, and a second row can have the same text.
fn is_disturbed() -> [Value; 11] {
    let page = json!({ "page": true });
    [
        json!({ "submit": { "form": { "label": "Send" }, "fields": [] } }),
        json!({ "submit": {
            "form": { "heading": "Send a message" },
            "fields": [{ "label": "Message", "value": "Hello" }],
        } }),
        json!({ "expect_count": { "in": page, "exactly": 3 } }),
        json!({ "expect_count": { "in": page, "at_least": 3 } }),
        json!({ "expect_count": { "in": { "heading": "Messages" }, "at_most": 3 } }),
        json!({ "expect_order": { "in": page, "texts": ["First", "Second"] } }),
        json!({ "expect_absent": { "target": page, "text": "Hello" } }),
        json!({ "follow": { "link": "Messages" } }),
        json!({ "expect_text": { "target": { "link": "Messages" }, "contains": "Messages" } }),
        json!({ "expect_text": { "target": { "heading": "Messages" }, "contains": "Messages" } }),
        json!({ "expect_field": { "label": "Work", "within": { "item": "Hello" }, "value": "" } }),
    ]
}

#[test]
fn a_check_that_only_reads_runs_on_live_data_too() {
    for step in reads() {
        let only = check(&[json!([{ "open": "/" }, step])]);
        assert!(!only.is_only_for_the_school(), "{step}");
    }
    let all = check(&[Value::from(reads().to_vec())]);
    assert!(!all.is_only_for_the_school());
}

/// One such step is enough, wherever it stands.
#[test]
fn a_check_that_others_can_disturb_is_only_for_the_school() {
    let read = json!([{ "open": "/" }, { "expect_status": 200 }]);
    let mut unnoticed = Vec::new();
    for step in is_disturbed() {
        let mut last = reads().to_vec();
        last.push(step.clone());
        for scenes in [
            vec![json!([step]), read.clone()],
            vec![read.clone(), read.clone(), last.into()],
        ] {
            if !check(&scenes).is_only_for_the_school() {
                unnoticed.push(step.to_string());
            }
        }
    }
    assert_eq!(unnoticed, [""; 0]);
}

/// Nothing else notices a database change that spoils old rows.
#[test]
fn each_release_has_a_check_that_only_reads() {
    let releases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../releases");
    let all = fs::read_dir(releases)
        .unwrap()
        .map(|one| one.unwrap().path());
    let folders: Vec<_> = all.filter(|path| path.is_dir()).collect();
    assert!(folders.len() >= 2, "{folders:?}");
    for release in folders {
        let files = fs::read_dir(release.join("checks")).unwrap();
        let mut checks = files.map(|file| {
            let text = fs::read_to_string(file.unwrap().path()).unwrap();
            serde_json::from_str::<Check>(&text).unwrap()
        });
        assert!(
            checks.any(|check| !check.is_only_for_the_school()),
            "{}",
            release.display()
        );
    }
}

/// The app that each release has (`releases/make`).
const APPS: [(&str, &str); 2] = [
    ("release-1", "guests/class-app"),
    ("release-2", "guests/class-app-v2"),
];

/// A teacher's list of all hand-ins is refused when it is too long, and nobody can delete one. So a page that loads
/// the whole list would fail such a check at every update from then on.
#[test]
fn a_check_on_live_data_opens_no_page_that_loads_all_hand_ins() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let releases = fs::read_dir(root.join("releases")).unwrap();
    let folders = releases.filter(|one| one.as_ref().unwrap().path().is_dir());
    assert_eq!(folders.count(), APPS.len(), "a release is missing in APPS");
    let mut opened = Vec::new();
    for (release, app) in APPS {
        let loads_all = |path: &str| {
            let name = path.split('?').next().unwrap().trim_start_matches('/');
            let name = if name.is_empty() { "home" } else { name };
            let page = root.join(app).join("pages").join(format!("{name}.php"));
            let page = fs::read_to_string(page).unwrap();
            page.contains("$api->submissions()")
        };
        assert!(loads_all("/submissions"), "{app} asks in another way now");
        for file in fs::read_dir(root.join("releases").join(release).join("checks")).unwrap() {
            let text = fs::read_to_string(file.unwrap().path()).unwrap();
            let check: Check = serde_json::from_str(&text).unwrap();
            if check.is_only_for_the_school() {
                continue;
            }
            let scenes = check.scenes.as_slice().iter();
            for step in scenes.flat_map(|scene| scene.steps.as_slice()) {
                if let Step::Do(Action::Open(path)) = step
                    && loads_all(&path.to_string())
                {
                    opened.push(format!("{release}: {path}"));
                }
            }
        }
    }
    assert_eq!(opened, [""; 0]);
}
