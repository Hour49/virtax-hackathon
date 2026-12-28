//! The owner's file about the app: what is taken from it, and what is refused.

use crate::site::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use yours_testkit::build::release;
use yours_updates::record::{AppFacts, BadFacts, BadJourney};

fn good() -> Value {
    json!({
        "version": 1,
        "release": "release-2",
        "known_pages": ["/", "/messages"],
        "shared_parts": ["head", "nav"],
        "journeys": [
            journey("one", &[("pupil-1", json!([{ "open": "/" }, { "open": "/messages?from=me" }]))]),
            journey("two", &[("teacher-1", json!([{ "open": "/messages" }]))]),
        ],
    })
}

fn read(file: &Value) -> Result<AppFacts, BadFacts> {
    AppFacts::read(file.to_string().as_bytes(), &release("release-2"))
}

fn refused(change: impl FnOnce(&mut Value)) -> String {
    let mut file = good();
    change(&mut file);
    read(&file).unwrap_err().to_string()
}

#[test]
fn a_good_file_is_what_the_recorder_gets() {
    let facts = read(&good()).unwrap();
    assert_eq!(
        facts.known_pages,
        ["/", "/messages"].map(str::to_owned).into()
    );
    assert_eq!(facts.shared_parts, ["head", "nav"]);
    let ids: Vec<_> = facts.journeys.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["one", "two"]);
}

#[test]
fn what_does_not_follow_the_format_is_refused_with_its_place() {
    type Change = fn(&mut Value);
    let changes: [Change; 7] = [
        |file| file["more"] = json!(1),
        |file| file["journeys"][0]["more"] = json!(1),
        |file| file["version"] = json!(2),
        |file| file["release"] = json!("Not An ID"),
        |file| file["journeys"][0]["scenes"] = json!([]),
        |file| file["journeys"][0]["scenes"][0]["steps"][0] = json!({ "expect_status": 200 }),
        |file| {
            file.as_object_mut().unwrap().remove("known_pages");
        },
    ];
    for change in changes {
        let why = refused(change);
        assert!(
            why.starts_with("it does not follow its format, at line 1, column "),
            "{why}"
        );
    }
    let cut = AppFacts::read(b"{\n  \"version\": 1,\n", &release("release-2"));
    assert_eq!(cut, Err(BadFacts::NotTheFormat { line: 3, column: 0 }));
}

#[test]
fn every_rule_names_the_place_that_breaks_it() {
    let page = "it is not the absolute path of a page, without a query";
    for wrong in [
        "messages",
        "",
        "//other.example/",
        "https://other.example/",
        "/messages?a=1",
        "/messages#a",
    ] {
        let why = refused(|file| file["known_pages"][1] = json!(wrong));
        assert_eq!(why, format!("known_pages, entry 2: {page}"), "{wrong}");
    }
    for list in ["known_pages", "shared_parts"] {
        let why = refused(|file| file[list][1] = file[list][0].clone());
        assert_eq!(why, format!("{list}, entry 2: it is there twice"));
    }
    for list in ["known_pages", "shared_parts", "journeys"] {
        assert_eq!(
            refused(|file| file[list] = json!([])),
            format!("{list} is empty")
        );
    }
    let why = refused(|file| file["shared_parts"][0] = json!("nav >"));
    assert_eq!(why, "shared_parts, entry 1: it is no CSS selector");
    let why = refused(|file| file["release"] = json!("release-1"));
    assert_eq!(why, "release: it is about release-1");
}

#[test]
fn a_journey_that_the_recorder_would_refuse_is_refused_here() {
    let mut twice = good();
    twice["journeys"][1]["id"] = json!("one");
    assert!(matches!(
        read(&twice),
        Err(BadFacts::Journey(BadJourney::IdTwice(_)))
    ));
    let why = refused(|file| file["journeys"][1]["id"] = json!("check"));
    assert_eq!(why, "journeys: two journeys have the ID check");
    let why = refused(|file| {
        file["journeys"][0]["scenes"][0]["steps"][0] = json!({ "follow": { "link": "Messages" } });
    });
    assert_eq!(
        why,
        "journeys: a scene of the journey one does not start with `open`"
    );
    let why = refused(|file| {
        file["journeys"][0]["source"] = json!({ "kind": "person", "person": "pupil-1" });
    });
    assert_eq!(why, "journeys: the journey one is one of a real person");
}

/// Either the page is missing in the list, or the journey has a slip and looks at nothing.
#[test]
fn a_journey_opens_only_known_pages() {
    let why = refused(|file| file["known_pages"] = json!(["/"]));
    assert_eq!(
        why,
        "journeys: one opens /messages, which is not in known_pages"
    );
}

/// Only the owner says it, and only about a page of the app. A slip would leave the page as it is, and nobody would hear why
/// an update never comes to its end.
#[test]
fn an_endless_page_is_one_of_the_known_pages() {
    assert_eq!(read(&good()).unwrap().endless_pages, BTreeSet::new());
    let mut file = good();
    file["endless_pages"] = json!(["/messages"]);
    let expected = BTreeSet::from(["/messages".to_owned()]);
    assert_eq!(read(&file).unwrap().endless_pages, expected);
    for wrong in ["/calendar", "/messages?of=me", "messages"] {
        let why = refused(|file| file["endless_pages"] = json!(["/messages", wrong]));
        assert_eq!(why, "endless_pages, entry 2: it is not in known_pages");
    }
    let why = refused(|file| file["endless_pages"] = json!(["/messages", "/messages"]));
    assert_eq!(why, "endless_pages, entry 2: it is there twice");
}
