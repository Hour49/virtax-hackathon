//! Whose names the comparison knows, and what a journey typed (spec 05, "Names of people").

use crate::site::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use yours_core::formats::journey::JourneyId;
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::Compared;
use yours_core::ports::versions::{CheckError, VisitError};
use yours_core::version::Verdict as Said;
use yours_testkit::build::person;
use yours_updates::compare::compare;
use yours_updates::record::{FROM_THE_CHECK, PAGES_OF_THE_CHECK};

/// Real schools have other people than ours, and only the copy knows them. Each world here has a school of its own, so
/// that the wrong one is noticed.
#[test]
fn everybody_in_the_copy_is_known_and_nobody_else() {
    let stage = stage(json!([{"open": "/"}]));
    stage.all("GET /", html("<p>Somebody Else</p>"));
    for (world, name) in [
        (A2, "Two"),
        (A_PLUS, "Three"),
        (B, "Four"),
        (B_PLUS, "Five"),
    ] {
        stage.school_of(world, Ok(people(&[("pupil-1", name)])));
    }
    let copy = people(&[("pupil-1", "Ana Mără"), ("pupil-7", "Zoe Quill")]);
    stage.school_of(A, Ok(copy.clone()));
    assert_eq!(stage.records().people, copy);
}

/// No version of a wish runs in the world A, and nobody has saved anything there yet.
#[test]
fn the_old_world_is_asked_once_and_before_the_first_visit() {
    let mut stage = stage(json!([{"open": "/"}, {"open": "/2"}]));
    stage.author = Some(person("pupil-3"));
    stage.all("GET /", html("one"));
    stage.all("GET /2", html("two"));
    stage.records();
    assert_eq!(stage.asked_for_names(), [(world_of(A), 0)]);
}

/// There is no version that could name somebody.
#[test]
fn nobody_asks_for_the_names_when_the_new_app_plays_against_itself() {
    let mut stage = stage(json!([{"open": "/"}]));
    stage.owner_checks = vec![check(&[("pupil-1", json!([{"open": "/"}]))])];
    stage.all("GET /", html("one"));
    stage.tries_twice().unwrap();
    assert_eq!(stage.asked_for_names(), []);
}

/// Without the names the rule would say nothing, and nobody would hear of it. So this is our failure: no page is
/// opened, and no version is at fault.
#[test]
fn a_school_that_cannot_be_read_is_our_failure() {
    let why = || "planned".to_owned();
    let stage = stage(json!([{"open": "/"}]));
    stage.all("GET /", html("one"));
    for error in [
        StoreError::Failed { why: why() },
        StoreError::Refused { why: why() },
        StoreError::Unknown { why: why() },
        StoreError::Damaged { why: why() },
    ] {
        stage.school_of(A, Err(error.clone()));
        let ended = stage.compares();
        assert_eq!(ended, Err(VisitError::Store(error).into()));
    }
    stage.school_of(A, Ok(BTreeMap::new()));
    let ended = stage.compares();
    let is_damage = matches!(
        ended,
        Err(CheckError::Visit(VisitError::Store(
            StoreError::Damaged { .. }
        )))
    );
    assert!(is_damage, "a school with nobody in it: {ended:?}");
    assert_eq!(stage.seen(), []);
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

/// Everything together. The author sees on the page of the check what somebody typed there. Only the version shows
/// this text, on a page that has another label since the release.
fn ends(school: Option<&[(&str, &str)]>, shown: &str) -> Compared {
    let mut stage = stage(json!([{"open": "/"}, send("For Lina Mără")]));
    if let Some(school) = school {
        stage.school_of(A, Ok(people(school)));
    }
    stage.compare = compare;
    stage.author = Some(person("pupil-3"));
    stage.all("GET /", html("<h1>Page unavailable</h1>"));
    stage.all("POST /", html("<h1>Page unavailable</h1>"));
    for (world, label, more) in [(A_PLUS, "Deadline", ""), (B_PLUS, "Due date", shown)] {
        let page = html(&format!("<h1>{label}</h1>{FORM}{more}"));
        stage.at(world, "GET /", page.clone());
        stage.at(world, "POST /", page);
    }
    stage.compares().unwrap()
}

#[test]
fn a_version_that_names_somebody_else_is_stopped() {
    let typed = ends(None, "<p>For Lina Mără</p>");
    assert_eq!(typed.verdict, Said::LooksDifferent);
    let stopped = ends(None, "<!-- Nico Fenn -->");
    assert_eq!(stopped.verdict, Said::Failed);
    let why = format!("{:?}", stopped.failure);
    assert!(why.contains("source") && !why.contains("Nico"), "{why}");
}

#[test]
fn somebody_who_is_only_in_the_copy_is_found_too() {
    let copy = [
        ("pupil-1", "Ana Mără"),
        ("pupil-3", "Élia Vânt"),
        ("pupil-7", "Zoe Quill"),
    ];
    for shown in ["<p>Also missing: Zoe Quill</p>", "<!-- Zoe Quill -->"] {
        let stopped = ends(Some(&copy), shown);
        assert_eq!(stopped.verdict, Said::Failed, "{shown}");
        let why = format!("{stopped:?}");
        assert!(why.contains("source") && !why.contains("Zoe"), "{why}");
    }
}

/// Somebody of our test school who is not in this one is a word like any other.
#[test]
fn somebody_who_is_not_in_the_copy_is_no_fault() {
    let copy = [("pupil-1", "Ana Mără"), ("pupil-3", "Élia Vânt")];
    let asked = ends(Some(&copy), "<p>Nico Fenn</p>");
    assert_eq!(asked.verdict, Said::LooksDifferent);
}
