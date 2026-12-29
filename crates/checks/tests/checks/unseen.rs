//! What counts on an answer from 500 on. No person ever sees that page, because the router shows ours in its place.

use crate::site::{Site, check, in_the_app, page, redirect, run, steps};
use serde_json::{Value, json};
use std::sync::Arc;
use yours_core::formats::check::FailureReason;
use yours_core::ports::versions::StepRun;

const TASKS: &str = r#"<h1>Tasks</h1>
<ul><li>Worksheet</li><li>Essay</li></ul>
<form method="post" action="/send">
<label>Message <textarea name="text">Hello</textarea></label>
<button>Send message</button>
</form>"#;

/// Every kind of step that looks at a page. All of them are true for `TASKS`.
fn true_there() -> [Value; 7] {
    let all = json!({"page": true});
    [
        json!({"expect_text": {"target": all, "contains": "Worksheet"}}),
        json!({"expect_absent": {"target": all, "text": "Use this task"}}),
        json!({"expect_count": {"in": all, "exactly": 2}}),
        json!({"expect_count": {"in": all, "at_least": 1}}),
        json!({"expect_count": {"in": all, "at_most": 3}}),
        json!({"expect_order": {"in": all, "texts": ["Worksheet", "Essay"]}}),
        json!({"expect_field": {"label": "Message", "value": "Hello"}}),
    ]
}

/// What this step says on `TASKS` with this status.
fn says(status: u16, step: &Value) -> StepRun {
    let site = Site::new().on("GET /tasks", page(status, in_the_app(TASKS)));
    let check = check(json!([{"open": "/tasks"}, step]));
    let mut run = run(&Arc::new(site), &check).unwrap();
    assert_eq!(run.steps[0], StepRun::Passed);
    run.steps.remove(1)
}

#[test]
fn what_stands_there_counts_only_if_somebody_can_see_it() {
    for step in true_there() {
        for status in [200, 404, 499] {
            assert_eq!(says(status, &step), StepRun::Passed, "{status}: {step}");
        }
        for status in [500, 502, 599] {
            let StepRun::Failed(failure) = says(status, &step) else {
                panic!("{status}: {step} counts")
            };
            assert_eq!(failure.reason, FailureReason::ExpectationFailed);
            // So the AI hears that the page broke.
            let observed = failure.observed.status.map(u64::from);
            assert_eq!(observed, Some(status.into()));
        }
    }
}

/// These two don't ask the page.
#[test]
fn its_status_and_what_is_saved_count() {
    let saved = json!({"done": true});
    let parameters = json!({"assignment": 5, "n": 1});
    let record = json!({"record": "step", "parameters": parameters, "equals": saved});
    let site = Site::new().on("GET /tasks", page(502, in_the_app(TASKS)));
    let asks = json!([{"open": "/tasks"}, {"expect_status": 502}, {"expect_record": record}]);
    let (words, _) = steps(site.record(Ok(Some(saved))), asks);
    assert_eq!(words, ["ok", "ok", "ok"]);
}

/// Without the wish, a target that is there twice makes a check bad, whatever the status is.
#[test]
fn a_target_that_is_missing_or_there_twice_keeps_its_reason() {
    let twice = "<section><h2>Plan</h2></section>".repeat(2);
    for (main, reason) in [(TASKS, "not_found"), (&*twice, "ambiguous_target")] {
        let site = Site::new().on("GET /", page(502, in_the_app(main)));
        let absent = json!({"expect_absent": {"target": {"heading": "Plan"}, "text": "Day"}});
        let (words, _) = steps(site, json!([{"open": "/"}, absent]));
        assert_eq!(words, ["ok", reason]);
    }
}

/// The app's error page has its whole menu. So a wish that adds a page and breaks the home page could pass its check, which
/// opens the home page and follows the new link.
#[test]
fn nobody_clicks_on_a_page_that_they_never_see() {
    let says = |status: u16, step: &Value| {
        let site = Site::new().on("GET /", page(status, in_the_app(TASKS)));
        let site = site.page("/assignments", TASKS).page("/sent", TASKS);
        let site = site.on("POST /send", redirect(303, "/sent"));
        let scene = json!([{"open": "/"}, step, {"expect_status": 200}, {"open": "/sent"}]);
        let (words, site) = steps(site, scene);
        (words.join(" "), site.asked().len())
    };
    let follows = json!({"follow": {"link": "Assignments"}});
    let sends = json!({"submit": {"form": {"label": "Send message"}, "fields": []}});
    for (step, asked) in [(follows, 3), (sends, 4)] {
        for status in [200, 404, 499] {
            let goes_on = ("ok ok ok ok".to_owned(), asked);
            assert_eq!(says(status, &step), goes_on, "{status}: {step}");
        }
        for status in [500, 502, 599] {
            let ends = ("ok expectation_failed - -".to_owned(), 1);
            assert_eq!(says(status, &step), ends, "{status}: {step}");
        }
    }
    let missing = json!({"follow": {"link": "Falling behind"}});
    assert_eq!(says(502, &missing).0, "ok not_found - -");
}

/// The message is saved, and then the app can't make the page that says so.
#[test]
fn the_page_after_it_counts_again() {
    let sees = |text| json!({"expect_text": {"target": {"page": true}, "contains": text}});
    let site = Site::new().page("/tasks", TASKS);
    let site = site.on("POST /send", page(502, in_the_app("<p>Sent</p>")));
    let (words, _) = steps(
        site,
        json!([
            {"open": "/tasks"},
            {"submit": {"form": {"label": "Send message"}, "fields": []}},
            sees("Sent"),
            {"open": "/tasks"},
            sees("Worksheet"),
        ]),
    );
    assert_eq!(words, ["ok", "ok", "expectation_failed", "ok", "ok"]);
}
