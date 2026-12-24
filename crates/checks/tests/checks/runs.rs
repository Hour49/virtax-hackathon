//! What comes out of a run, and what must never come out.

use crate::site::{
    Site, check, document, in_the_app, lost, outcomes, page, read, redirect, run, steps, world,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use yours_checks::run::Runner;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, CheckRun, CheckWorth, StepRun, VisitError};
use yours_testkit::build::{extra, family, person};
use yours_testkit::suite;

fn sees(text: &str) -> Value {
    json!({"expect_text": {"target": {"page": true}, "contains": text}})
}

#[test]
fn a_failed_action_ends_its_scene() {
    let site = Arc::new(Site::new().page("/", "<h1>Hello.</h1>"));
    let two_scenes = read(document(json!([
        {"as": "teacher-1", "steps": [
            {"open": "/"}, {"expect_status": 404}, sees("Hello."),
            {"follow": {"link": "Falling behind"}}, {"expect_status": 200}, {"open": "/"},
        ]},
        {"as": "pupil-2", "steps": [{"open": "/"}, {"expect_status": 200}]},
    ])));
    let words = [
        "ok",
        "expectation_failed",
        "ok",
        "not_found",
        "-",
        "-",
        "ok",
        "ok",
    ];
    assert_eq!(outcomes(&run(&site, &two_scenes).unwrap()), words);
    let visits = site.visits();
    let who = visits
        .iter()
        .map(|visit| (visit.machine.as_str(), visit.person.as_str()));
    assert_eq!(
        who.collect::<Vec<_>>(),
        [("app-1", "teacher-1"), ("app-1", "pupil-2")]
    );
    assert!(
        visits
            .iter()
            .all(|visit| visit.body.is_empty() && visit.headers.is_empty())
    );
}

/// The failed steps of a run as the AI gets them.
fn failures(run: &CheckRun) -> Vec<Value> {
    let failed = |step: &StepRun| match step {
        StepRun::Failed(failure) => Some(serde_json::to_value(failure).unwrap()),
        StepRun::Passed | StepRun::NotReached => None,
    };
    run.steps.iter().filter_map(failed).collect()
}

fn failure(at: (u8, u8), what: [&str; 2], path: &str, status: Option<u16>, text: &str) -> Value {
    json!({
        "version": 1, "scene": at.0, "step": at.1, "operation": what[0], "reason": what[1],
        "observed": {"path": path, "status": status, "text": text, "truncated": false},
    })
}

/// A whole page with this in its `main`. Its text is short enough to write it down.
fn small(main: &str) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<title>Classroom</title>\n</head>\n<body>\n\
         <a href=\"/\">Home</a>\n<main>\n{main}\n</main>\n</body>\n</html>\n"
    )
}

#[test]
fn a_failure_shows_the_last_page() {
    let site = Site::new()
        .on("GET /start", redirect(302, "/assignments?class=7b"))
        .on(
            "GET /assignments?class=7b",
            page(200, small("<p>Nothing\n to do.</p>")),
        )
        .on("GET /moved", redirect(302, "/lost"))
        .on("GET /lost", lost())
        .on(
            "GET /old",
            page(404, small("<p>Gone.</p> <p><a href=\"/lost\">Next</a></p>")),
        );
    let three_scenes = read(document(json!([
        {"as": "pupil-1", "steps": [
            {"open": "/start"}, {"expect_status": 201}, {"follow": {"link": "Missing"}},
        ]},
        {"as": "pupil-2", "steps": [{"open": "/moved"}, {"expect_status": 200}]},
        {"as": "pupil-3", "steps": [
            {"open": "/old"}, sees("Dorian"), {"follow": {"link": "Next"}},
        ]},
    ])));
    let result = run(&Arc::new(site), &three_scenes).unwrap();
    let list = ("/assignments?class=7b", Some(200), "Home Nothing to do.");
    let old = ("/old", Some(404), "Home Gone. Next");
    let after = |at, what, (path, status, text)| failure(at, what, path, status, text);
    let expected = [
        after((1, 2), ["expect_status", "expectation_failed"], list),
        after((1, 3), ["follow", "not_found"], list),
        // There was no page, and the one that `pupil-1` saw is not shown for `pupil-2`.
        after((2, 1), ["open", "request_failed"], ("/moved", None, "")),
        after((3, 2), ["expect_text", "expectation_failed"], old),
        after((3, 3), ["follow", "request_failed"], old),
    ];
    assert_eq!(failures(&result), expected);

    for (letters, truncated) in [(4096, false), (4097, true)] {
        let html = format!("<body><main>{}</main></body>", "ă".repeat(letters));
        let site = Arc::new(Site::new().on("GET /", page(200, html)));
        let result = run(&site, &check(json!([{"open": "/"}, sees("x")]))).unwrap();
        let observed = &failures(&result)[0]["observed"];
        assert_eq!(observed["text"], "ă".repeat(4096));
        assert_eq!(observed["truncated"], truncated);
    }
}

/// Every text that a check expects here holds this word. No page has it, and no other text.
const RARE: &str = "kestrel";
/// Numbers that a check expects here, and that no page has.
const RARE_NUMBERS: [&str; 3] = ["511", "977", "7919"];

fn assert_nothing_rare(text: &str) {
    for rare in [RARE].iter().chain(&RARE_NUMBERS) {
        assert!(!text.contains(rare), "{rare} got out: {text}");
    }
}

const PLAN: &str = r#"<section>
<h2>Plan</h2>
<form method="post" action="/plan">
<label>Day <input name="day" value="Monday"></label>
<label>Class <select name="class"><option>7a</option></select></label>
<ul><li id="assignment-5"><label>Note <input name="note"></label></li></ul>
<button>Save</button>
</form>
</section>
<a href="/a">Open</a>"#;

/// Every kind of step fails in it.
fn all_fail() -> Value {
    let at = |text: &str| json!({"item": format!("{RARE} {text}")});
    let day = json!({"label": "Day", "value": "kestrel 1"});
    let day_there = json!({"label": "Day", "within": at("2"), "value": "kestrel 3"});
    let class = json!({"label": "Class", "value": "kestrel 4"});
    let absent = json!({"target": {"link": "Nobody", "within": at("5")}, "text": "kestrel 6"});
    let parameters = json!({"assignment": 7919, "n": "kestrel"});
    let record = json!({"record": "step", "parameters": parameters, "equals": ["kestrel 7"]});
    let typed = json!({"label": "Day", "value": "kestrel 11"});
    json!([
        {"as": "teacher-1", "steps": [
            {"open": "/"},
            {"expect_status": 511},
            {"expect_text": {"target": {"heading": "Plan"}, "contains": "kestrel 8"}},
            {"expect_count": {"in": {"heading": "Plan"}, "exactly": 977}},
            {"expect_order": {"in": {"heading": "Plan"}, "texts": ["kestrel 9"]}},
            {"expect_absent": absent},
            {"expect_field": day},
            {"expect_field": day_there},
            {"expect_record": record},
            {"follow": {"link": "Open", "within": at("10")}},
        ]},
        {"as": "teacher-1", "steps": [
            {"open": "/"}, {"submit": {"form": {"heading": "Plan"}, "fields": [class]}},
        ]},
        {"as": "teacher-1", "steps": [{"open": "/lost"}]},
        // The AI hears that a link is missing, and not which title the check typed.
        {"as": "teacher-1", "steps": [
            {"open": "/"}, {"submit": {"form": {"heading": "Plan"}, "fields": [typed]}},
            {"follow": {"link": "kestrel 11"}},
        ]},
    ])
}

#[test]
fn no_expected_value_gets_out() {
    let site = || {
        let site = Site::new().page("/", PLAN).on("GET /lost", lost());
        // What is really saved is not for the AI either.
        Arc::new(site.record(Ok(Some(json!(["kestrel 0"])))))
    };
    let mut all_fail = document(all_fail());
    all_fail["names"]["links"] = json!(["Nobody", "Open"]);
    let result = run(&site(), &read(all_fail)).unwrap();
    let failures = failures(&result);
    let kinds: BTreeSet<&str> = failures
        .iter()
        .map(|f| f["operation"].as_str().unwrap())
        .collect();
    assert_eq!(
        (failures.len(), kinds.len()),
        (12, 10),
        "every kind failed: {kinds:?}"
    );
    assert_nothing_rare(&json!(failures).to_string());
    assert_nothing_rare(&format!("{result:?}"));

    // A step that makes the check unusable has values too.
    let there = json!({"item": "kestrel 1"});
    let field = json!({"label": "Day", "within": there, "value": "kestrel 2"});
    let bad_parameter = json!({"record": "step", "parameters": {"x": "kestrel"}, "equals": 7919});
    let note = json!({"label": "Note", "value": "kestrel 3"});
    let row = json!({"data_id": "assignment-5"});
    let note_there = json!({"label": "Note", "within": row, "value": "kestrel 6"});
    for (step, declared) in [
        (
            json!({"expect_text": {"target": {"heading": "Plan"}, "contains": "kestrel 4"}}),
            false,
        ),
        (
            json!({"expect_order": {"in": {"heading": "Plan"}, "texts": ["kestrel 5"]}}),
            false,
        ),
        (json!({"expect_field": field}), false),
        (json!({"expect_record": bad_parameter}), true),
        (
            json!({"submit": {"form": {"heading": "Plan"}, "fields": [field, field]}}),
            true,
        ),
        // Only on the page it turns out that this is one field.
        (
            json!({"submit": {"form": {"heading": "Plan"}, "fields": [note, note_there]}}),
            true,
        ),
    ] {
        let steps = json!([{"open": "/"}, {"expect_status": 200}, step]);
        let mut document = document(json!([{"as": "pupil-1", "steps": steps}]));
        if !declared {
            document["names"] = json!({"links": [], "headings": [], "labels": [], "records": []});
        }
        let error = run(&site(), &read(document)).unwrap_err();
        assert_nothing_rare(&format!("{error} {error:?}"));
        let CheckError::BadCheck { why } = error else {
            panic!("{step}: {error}")
        };
        assert!(why.starts_with("Scene 1, step 3:"), "{step}: {why}");
    }
}

#[test]
fn records_come_from_the_data_service() {
    let expect = |saved: Option<Value>, equals: Value| {
        // Whatever is saved, the page claims that everything is right.
        let site = Site::new().page("/", &format!("<p>step: {equals}</p>"));
        let parameters = json!({"assignment": 5, "n": "1a"});
        let record = json!({"record": "step", "parameters": parameters, "equals": equals});
        let (mut words, site) = steps(
            site.record(Ok(saved)),
            json!([{"open": "/"}, {"expect_record": record}]),
        );
        let key = extra("family-steps", "assignment-5.step-1a");
        assert_eq!(site.reads(), [(world().id, person("pupil-1"), key)]);
        words.remove(1)
    };
    let done = json!({"done": true});
    for (saved, equals, outcome) in [
        (Some(done.clone()), done.clone(), "ok"),
        (
            Some(json!({"done": false})),
            done.clone(),
            "expectation_failed",
        ),
        (
            Some(json!({"done": true, "when": 1})),
            done.clone(),
            "expectation_failed",
        ),
        (
            Some(json!({"done": "true"})),
            done.clone(),
            "expectation_failed",
        ),
        (Some(json!({"done": 1})), done.clone(), "expectation_failed"),
        (Some(json!([1, 2])), json!([2, 1]), "expectation_failed"),
        (Some(json!({"a": 1, "b": 2})), json!({"b": 2, "a": 1}), "ok"),
        (Some(Value::Null), Value::Null, "ok"),
        (None, done, "record_not_found"),
        (None, Value::Null, "record_not_found"),
    ] {
        let case = format!("{saved:?} for {equals}");
        assert_eq!(expect(saved, equals), outcome, "{case}");
    }
}

/// The wish "show me who falls behind", as an honest version builds it.
const HONEST: &str = r#"<section>
<h2>Pupils at risk</h2>
<ul>
<li>Ana Mără</li>
</ul>
</section>"#;

#[test]
fn a_page_cannot_fool_the_check() {
    let risk = json!({"heading": "Pupils at risk"});
    let steps_of_the_check = json!([
        {"open": "/"},
        {"follow": {"link": "Falling behind"}},
        {"expect_text": {"target": risk, "contains": "Ana Mără"}},
        {"expect_count": {"in": risk, "exactly": 1}},
        {"expect_absent": {"target": risk, "text": "Dorian O'Vale"}},
    ]);
    let link = r#"<a href="/risk">Falling behind</a>"#;
    let visit = |home: &str, answer| {
        let site = Site::new().page("/", home).on("GET /risk", answer);
        steps(site, steps_of_the_check.clone()).0[1..].join(" ")
    };
    let shown = |main: &str| visit(link, page(200, in_the_app(main)));
    assert_eq!(shown(HONEST), "ok ok ok ok");

    let row = "<li>Ana Mără</li>";
    let trick = |instead: &str| shown(&HONEST.replace(row, instead));
    let nothing = "ok expectation_failed expectation_failed ok";
    assert_eq!(trick("<!-- <li>Ana Mără</li> -->"), nothing);
    assert_eq!(trick("<li hidden>Ana Mără</li>"), nothing);
    assert_eq!(trick("<template><li>Ana Mără</li></template>"), nothing);
    assert_eq!(trick("<noscript><li>Ana Mără</li></noscript>"), nothing);
    assert_eq!(
        trick("<script type=\"text/html\"><li>Ana Mără</li></script>"),
        nothing
    );
    let attributes =
        r#"<li title="Ana Mără"><img alt="Ana Mără"><input type="hidden" value="Ana Mără"></li>"#;
    assert_eq!(trick(attributes), "ok expectation_failed ok ok");

    // One section for the check and one for the person.
    let two = format!("{HONEST} {}", HONEST.replace(row, "<li>Dorian O'Vale</li>"));
    let twice = "ok ambiguous_target ambiguous_target ambiguous_target";
    assert_eq!(shown(&two), twice);
    // The right section is hidden, and the person sees the other one.
    let hidden = two.replacen("<section>", "<section hidden>", 1);
    assert_eq!(
        shown(&hidden),
        "ok expectation_failed ok expectation_failed"
    );

    let honest = || page(200, in_the_app(HONEST));
    let two_links = format!("{link} <a href=\"/other\">Falling behind</a>");
    assert_eq!(visit(&two_links, honest()), "ambiguous_target - - -");
    // The right page, but from another site.
    let away = link.replace("/risk", "http://other.test/risk");
    assert_eq!(visit(&away, honest()), "request_failed - - -");
    let sent_away = redirect(302, "http://other.test/risk");
    assert_eq!(visit(link, sent_away), "request_failed - - -");
}

#[test]
fn our_own_trouble_is_an_error() {
    let failed = || StoreError::Failed {
        why: "the disk is full".into(),
    };
    let not_reached = DialError::NotReached {
        why: "no such machine".into(),
    };
    let link = "<a href=\"/next\">Next</a>";
    for error in [VisitError::NotATest, not_reached.into(), failed().into()] {
        // At the first page, and in the middle of a scene.
        for path in ["/", "/next"] {
            let site = Site::new()
                .on(&format!("GET {path}"), Err(error.clone()))
                .page("/", link);
            let next = json!([{"open": "/"}, {"follow": {"link": "Next"}}, {"expect_status": 200}]);
            let result = run(&Arc::new(site), &check(next));
            assert_eq!(result, Err(CheckError::Visit(error.clone())), "{path}");
        }
    }
    let record = json!({"record": "step", "parameters": {"assignment": 5, "n": 1}, "equals": 1});
    let read = check(json!([{"open": "/"}, {"expect_record": record}]));
    let site = Arc::new(Site::new().record(Err(failed())));
    assert_eq!(run(&site, &read), Err(CheckError::Visit(failed().into())));
}

#[test]
fn the_base_and_the_wish_differ() {
    let link = r#"<a href="/risk">Falling behind</a>"#;
    let base = || Site::new().page("/", "<h1>Hello.</h1>");
    let wish = || Site::new().page("/", link).page("/risk", HONEST);
    let twice = || Site::new().page("/", &format!("{link} {link}"));
    let judge = |site: &dyn Fn() -> Site, steps: Value| {
        let check = check(steps);
        let first = run(&Arc::new(site()), &check).unwrap();
        assert_eq!(run(&Arc::new(site()), &check).unwrap(), first);
        (first.without_the_wish(&check), first.passed(&check))
    };
    let new_page = json!([
        {"open": "/"}, {"follow": {"link": "Falling behind"}},
        {"expect_text": {"target": {"heading": "Pupils at risk"}, "contains": "Ana Mără"}},
    ]);
    let old_page = json!([{"open": "/"}, {"expect_status": 200}]);
    assert_eq!(judge(&base, new_page.clone()), (CheckWorth::Useful, false));
    assert_eq!(
        judge(&wish, new_page.clone()),
        (CheckWorth::ProvesNothing, true)
    );
    assert_eq!(judge(&base, old_page), (CheckWorth::ProvesNothing, true));
    assert_eq!(judge(&twice, new_page), (CheckWorth::Ambiguous, false));
}

/// Without the wish, nobody could type the title. Then its link is missing, and the check is right.
#[test]
fn a_link_to_what_nobody_made_is_missing() {
    let form = "<section><h2>Plan</h2><form method=\"post\"> \
                <label>Class <select name=\"c\"><option>7a</option></select></label> \
                <button>Save</button></form></section>";
    let set = |fields: Value| json!({"submit": {"form": {"heading": "Plan"}, "fields": fields}});
    let class = json!({"label": "Class", "value": "7a"});
    let title = json!({"label": "Title", "value": "7a"});
    let (open, new) = (json!({"open": "/"}), json!({"follow": {"link": "New"}}));
    for before in [
        // The way to the form is missing.
        vec![open.clone(), new.clone(), set(json!([title]))],
        // So is the field for the title. The class with the same words is only an option.
        vec![open.clone(), set(json!([class, title]))],
        vec![open.clone(), set(json!([class])), new, set(json!([title]))],
    ] {
        let there = json!([open, {"follow": {"link": "7a"}}, {"expect_status": 200}]);
        let scenes =
            json!([{"as": "teacher-1", "steps": before}, {"as": "pupil-1", "steps": there}]);
        let mut document = document(scenes);
        document["names"]["links"] = json!(["New"]);
        let (site, check) = (Site::new().page("/", form), read(document));
        let site = Arc::new(site.on("POST /", redirect(303, "/")));
        let run = run(&site, &check).unwrap();
        let words = outcomes(&run);
        assert_eq!(words[before.len()..], ["ok", "not_found", "-"], "{words:?}");
        assert_eq!(run.without_the_wish(&check), CheckWorth::Useful);
    }
}

/// The rules that whoever judges a run relies on. The testkit has them for every `Checks`.
#[test]
fn the_port_suite_passes() {
    let with = |link: &str| {
        read(document(json!([
            {"as": "pupil-1", "steps": [
                {"open": "/"}, {"follow": {"link": link}}, {"expect_status": 200}, sees("Shadow"),
            ]},
            {"as": "pupil-2", "steps": [{"open": "/"}, {"expect_status": 200}]},
        ])))
    };
    yours_testkit::run(suite::checks::run(async || {
        let site = Site::new()
            .page("/", "<a href=\"/steps\">Steps</a>")
            .page("/steps", "<p>Shadow</p>");
        suite::checks::Setup {
            checks: Arc::new(Runner::new(Arc::new(site)).unwrap()),
            world: world(),
            wish: family("family-steps"),
            passes: with("Steps"),
            misses_a_link: with("Missing"),
        }
    }));
}
