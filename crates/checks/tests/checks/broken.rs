//! A page that the app could not make shows nothing of a wish, so a check may read nothing from it.

use crate::site::{Site, in_the_app, page, steps};
use serde_json::{Value, json};

/// What the class app shows, with the status 502, if a page of it throws (`guests/class-app/public/index.php`).
const BROKEN: &str = "<h1>Page unavailable</h1><div class=\"error-summary\"><p>We could not load this page. \
     Please try opening it again.</p></div><p><a href=\"/\">Return home</a></p>";

/// Steps that say only what is not there. Checks of our first ten wishes look at some pages with nothing else.
fn says_what_is_not_there() -> [Value; 3] {
    [
        json!({"expect_absent": {"target": {"page": true}, "text": "Use this task"}}),
        json!({"expect_count": {"in": {"page": true}, "exactly": 0}}),
        json!({"expect_count": {"in": {"page": true}, "at_most": 0}}),
    ]
}

fn looks_at(status: u16, main: &str, step: &Value) -> Vec<String> {
    let site = Site::new().on("GET /assignments", page(status, in_the_app(main)));
    steps(site, json!([{"open": "/assignments"}, step])).0
}

/// Without the wish each of these steps fails, so the check counts as useful. With a change that breaks the page, all of
/// them pass, twice, and the person reads that their wish has passed its test.
#[test]
fn a_page_that_breaks_does_not_show_that_something_is_gone() {
    for step in says_what_is_not_there() {
        let before = looks_at(200, "<ul><li>Use this task</li></ul>", &step);
        assert_eq!(before, ["ok", "expectation_failed"], "{step}");
        for status in [500, 502, 503] {
            let broken = looks_at(status, BROKEN, &step);
            assert_ne!(broken, ["ok", "ok"], "{status}: {step}");
        }
    }
}

/// That one has to stay: a check can look whether somebody else is kept out.
#[test]
fn a_page_that_is_refused_can_show_that_something_is_not_there() {
    for step in says_what_is_not_there() {
        for status in [403, 404] {
            let refused = looks_at(status, "<h1>Page unavailable</h1>", &step);
            assert_eq!(refused, ["ok", "ok"], "{status}: {step}");
        }
    }
}
