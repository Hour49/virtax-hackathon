//! Whose names the comparison knows, and what a journey typed (spec 05, "Names of people").

use crate::site::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yours_core::formats::journey::JourneyId;
use yours_core::version::Verdict as Said;
use yours_testkit::build::person;
use yours_updates::compare::compare;
use yours_updates::record::{FROM_THE_CHECK, PAGES_OF_THE_CHECK};

/// They come from the school that the test worlds are filled with, and not from a page.
#[test]
fn everybody_in_the_test_school_is_known() {
    let stage = stage(json!([{"open": "/"}]));
    stage.all("GET /", html("<p>Somebody Else</p>"));
    let school = std::fs::read("../../contracts/seed.json").unwrap();
    let school: Value = serde_json::from_slice(&school).unwrap();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let people = school["people"].as_array().unwrap().iter();
    let people = people.map(|one| (person(&text(&one["id"])), text(&one["name"])));
    let people: BTreeMap<_, _> = people.collect();
    assert_eq!(people.len(), 10);
    assert_eq!(stage.records().people, people);
}

fn send(note: &str) -> Value {
    let field = json!({"label": "Note", "value": note});
    json!({"submit": {"form": {"label": "Send"}, "fields": [field]}})
}

const FORM: &str =
    "<form method=\"post\"><label>Note <input name=\"n\"></label><button>Send</button></form>";

/// Whoever plays without being in the check opens its pages, as the check left them.
#[test]
fn what_each_journey_types_is_known() {
    let mut stage = stage(json!([{"open": "/"}, send("one"), send("two")]));
    stage.author = Some(person("pupil-3"));
    let day = json!([{"open": "/"}, send("three")]);
    stage.app.journeys = vec![
        journey("day", &[("pupil-3", day)]),
        journey(
            "strangers",
            &[("pupil-4", json!([{"open": "/"}, send("no")]))],
        ),
    ];
    stage.all("GET /", html(FORM));
    stage.all("POST /", html(FORM));
    let typed = stage.records().typed;
    let of = |id: &str| typed.get(&JourneyId::new(id).unwrap()).cloned();
    let words = |words: &[&str]| Some(words.iter().map(|word| (*word).to_owned()).collect());
    assert_eq!(of(FROM_THE_CHECK), words(&["one", "two"]));
    assert_eq!(of(PAGES_OF_THE_CHECK), words(&["one", "two"]));
    assert_eq!(of("day"), words(&["three"]));
    assert_eq!(of("strangers"), None);
}

/// Everything together. The author sees on the page of the check what somebody typed there.
#[test]
fn a_version_that_names_somebody_else_is_stopped() {
    let ends = |shown: &str| {
        let mut stage = stage(json!([{"open": "/"}, send("For Lina Mără")]));
        stage.compare = compare;
        stage.author = Some(person("pupil-3"));
        stage.all("GET /", html("<h1>Page unavailable</h1>"));
        stage.all("POST /", html("<h1>Page unavailable</h1>"));
        for world in [A_PLUS, B_PLUS] {
            let label = if world == A_PLUS {
                "Deadline"
            } else {
                "Due date"
            };
            let more = if world == A_PLUS { "" } else { shown };
            let page = html(&format!("<h1>{label}</h1>{FORM}{more}"));
            stage.at(world, "GET /", page.clone());
            stage.at(world, "POST /", page);
        }
        stage.compares().unwrap()
    };
    assert_eq!(ends("<p>For Lina Mără</p>").verdict, Said::LooksDifferent);
    let stopped = ends("<!-- Nico Fenn -->");
    assert_eq!(stopped.verdict, Said::Failed);
    let why = format!("{:?}", stopped.failure);
    assert!(why.contains("source") && !why.contains("Nico"), "{why}");
}
