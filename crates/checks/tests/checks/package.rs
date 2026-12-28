//! The runner for the app of a package. It knows the names and people that it is given, and none of the class app.

use crate::site::{Site, outcomes, read, world};
use serde_json::{Value, json};
use std::sync::Arc;
use yours_checks::run::Runner;
use yours_core::formats::check::Check;
use yours_core::ports::versions::{CheckError, CheckRun, Checks};
use yours_testkit::build::person;

const NAMES: &str = r#"{"links":["Boards"],"headings":["Boards"],"labels":["Start"]}"#;

fn run(check: &Check) -> Result<CheckRun, CheckError> {
    let site = Site::new()
        .page("/", r#"<a href="/boards">Boards</a>"#)
        .page("/boards", "<h1>Boards</h1><p>Harbour plan</p>");
    let runner = Runner::of(NAMES, [person("member-1")], Arc::new(site)).unwrap();
    yours_testkit::run(runner.run(check, None, &world()))
}

/// It declares no names of its own.
fn check(who: &str, step: Value) -> Check {
    read(json!({
        "version": 1,
        "names": {"links": [], "headings": [], "labels": [], "records": []},
        "scenes": [{"as": who, "steps": [{"open": "/"}, {"follow": {"link": "Boards"}}, step]}],
    }))
}

#[test]
fn a_package_brings_its_own_names_and_people() {
    let sees =
        json!({"expect_text": {"target": {"heading": "Boards"}, "contains": "Harbour plan"}});
    let good = run(&check("member-1", sees.clone())).unwrap();
    assert_eq!(outcomes(&good), ["ok", "ok", "ok"]);

    let of_the_class_app =
        json!({"expect_text": {"target": {"heading": "Hand in work"}, "contains": "x"}});
    for (check, names) in [
        (check("teacher-1", sees), "teacher-1"),
        (check("member-1", of_the_class_app), "Hand in work"),
    ] {
        match run(&check) {
            Err(CheckError::BadCheck { why }) => assert!(why.contains(names), "{why}"),
            other => panic!("{names}: {other:?}"),
        }
    }
}

#[test]
fn names_that_are_no_such_document_are_refused() {
    for names in ["", "{}", r#"{"links":["Boards"],"headings":[]}"#] {
        assert!(
            Runner::of(names, [], Arc::new(Site::new())).is_err(),
            "{names}"
        );
    }
}
