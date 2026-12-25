//! What is sent when a check fills in a form.

use crate::site::{Site, check, document, lost, outcomes, page, read, redirect, run, step, steps};
use serde_json::{Value, json};
use std::sync::Arc;
use yours_core::ports::guest::DialError;
use yours_core::ports::versions::{CheckError, CheckWorth};

/// The class app's own form.
pub const NEW_MESSAGE: &str = r#"
<section class="panel section">
<h2>New message</h2>
<p class="notice" id="message-privacy">Your parents can read messages you send to your teachers.</p>
<form method="post" action="/messages" enctype="application/x-www-form-urlencoded">
<input type="hidden" name="_form_id" value="0123456789abcdef0123456789abcdef">
<div class="field">
<label for="to">Recipient</label>
<select id="to" name="to" required>
<option value="">Choose recipient</option>
<option value="teacher-1">Mira Lumen</option>
<option value="teacher-2">Toma Brin</option>
</select>
</div>
<div class="field">
<label for="about_pupil">Pupil</label>
<select id="about_pupil" name="about_pupil" required>
<option value="">Choose pupil</option>
<option value="pupil-1">Ana Mără</option>
</select>
</div>
<div class="field">
<label for="text">Message</label>
<textarea id="text" name="text" required maxlength="8192" rows="7"></textarea>
</div>
<button type="submit">Send message</button>
</form>
</section>
"#;

/// Every kind of control, also the ones that are not sent.
const EVERY_KIND: &str = r#"
<form method="post" action="/plant">
<input type="hidden" name="_form_id" value="0123456789abcdef0123456789abcdef">
<input type="hidden" name="note" value="two&#10;lines">
<label>Step 1 <input type="checkbox" name="step[1]"></label>
<label><input type="checkbox" name="water" value="yes &amp; no" checked> Water it</label>
<input type="hidden" name="light" value="0">
<label><input type="checkbox" name="light" value="1" checked> Needs light</label>
<fieldset>
<legend>Colour</legend>
<label><input type="radio" name="colour" value="r" checked> Red</label>
<label><input type="radio" name="colour" value="g"> Green</label>
</fieldset>
<fieldset>
<legend>Size</legend>
<label><input type="radio" name="size" value="s"> Small</label>
</fieldset>
<label>Plant
<select name="plant">
<option value="" disabled>Choose a plant</option>
<option>
Fern &amp; moss
</option>
<option value="2">Ivy</option>
</select>
</label>
<select name="day"><option disabled selected>Choose a day</option><option>Monday</option></select>
<select name="pots[]" multiple><option selected>one</option><option selected>two</option><option>three</option></select>
<input name="closed" value="1" disabled>
<fieldset disabled><input name="closed_too" value="1"></fieldset>
<input value="no name">
<div hidden><input name="unseen" value="kept"></div>
<label>Signs <input name="signs"></label>
<button type="button" name="help" value="1">Help</button>
<button name="do" value="draft">Save draft</button>
<button name="do" value="send">Send</button>
</form>
"#;

/// Controls outside of their form.
const OUTSIDE: &str = r#"
<input type="hidden" name="week" value="51" form="plan">
<form id="plan" method="post" action="/plan">
<label>Day <input name="day"></label>
<input name="elsewhere" value="1" form="other">
</form>
<form id="other" method="post" action="/other"></form>
<label for="why">Why</label>
<textarea id="why" name="why" form="plan"></textarea>
<button form="plan" name="go" value="now">Save plan</button>
"#;

/// A form in each row. The parser moves the cells out of the forms, and only it knows which fields
/// belong to which form.
const ROWS: &str = r#"
<table>
<tr id="assignment-4"><form method="post" action="/steps"><td>Read the chart</td><td><label>Done <input type="checkbox" name="done" value="4"></label></td><td><button>Save step</button></td></form></tr>
<tr id="assignment-5"><form method="post" action="/steps"><td>Choose a plant</td><td><label>Done <input type="checkbox" name="done" value="5"></label></td><td><button>Save step</button></td></form></tr>
</table>
"#;

/// The form ends inside of a `div` that is still open.
const ENDS_EARLY: &str = r#"
<form method="post" action="/early"><div class="field"><label>First <input name="first"></label></form>
<label>Second <input name="second"></label><button>Keep</button></div>
"#;

/// What the check sends on which page, and the path and the body that a browser sends then.
/// The bodies come from Chromium 153: a small local server gave it these pages, a script set the same
/// fields and clicked the same button, and the server wrote down what arrived.
fn sent_by_a_browser() -> Vec<(&'static str, Value, &'static str, &'static str)> {
    let message = "1 + 1 = 2 & 50 %\nSalut, Mără!";
    let row = json!({"data_id": "assignment-5"});
    let done = json!({"label": "Done", "value": "on"});
    let done_there = json!({"label": "Done", "within": row, "value": "on"});
    vec![
        (
            NEW_MESSAGE,
            json!({"form": {"heading": "New message"}, "fields": [
                {"label": "Recipient", "value": "Mira Lumen"},
                {"label": "Pupil", "value": "Ana Mără"},
                {"label": "Message", "value": message},
            ], "button": "Send message"}),
            "/messages",
            "_form_id=0123456789abcdef0123456789abcdef&to=teacher-1&about_pupil=pupil-1\
             &text=1+%2B+1+%3D+2+%26+50+%25%0D%0ASalut%2C+M%C4%83r%C4%83%21",
        ),
        (
            EVERY_KIND,
            json!({"form": {"label": "Send"}, "fields": [
                {"label": "Signs", "value": "*-._~!'() Mără 🌱"},
                {"label": "Colour", "value": "Green"},
                {"label": "Step 1", "value": "on"},
                {"label": "Needs light", "value": ""},
            ]}),
            "/plant",
            "_form_id=0123456789abcdef0123456789abcdef&note=two%0D%0Alines&step%5B1%5D=on\
             &water=yes+%26+no&light=0&colour=g&plant=Fern+%26+moss&pots%5B%5D=one&pots%5B%5D=two\
             &unseen=kept&signs=*-._%7E%21%27%28%29+M%C4%83r%C4%83+%F0%9F%8C%B1&do=send",
        ),
        (
            OUTSIDE,
            json!({"form": {"label": "Save plan"}, "fields": [
                {"label": "Day", "value": "Monday"},
                {"label": "Why", "value": "Rain"},
            ]}),
            "/plan",
            "week=51&day=Monday&why=Rain&go=now",
        ),
        (
            ROWS,
            json!({"form": {"label": "Save step", "within": row}, "fields": [done_there]}),
            "/steps",
            "done=5",
        ),
        // Only the fields of this form count, so "Done" is found once.
        (
            ROWS,
            json!({"form": row, "fields": [done]}),
            "/steps",
            "done=5",
        ),
        (
            ENDS_EARLY,
            json!({"form": {"label": "Keep"}, "fields": [
                {"label": "First", "value": "a"},
                {"label": "Second", "value": "b"},
            ]}),
            "/early",
            "first=a&second=b",
        ),
    ]
}

#[test]
fn a_form_is_sent_like_a_browser() {
    for (main, submit, path, body) in sent_by_a_browser() {
        let (word, visits) = step(main, json!({"submit": submit}));
        assert_eq!(word, "ok", "{path}");
        let [sent] = &*visits else {
            panic!("not one request: {visits:?}")
        };
        assert_eq!(sent.what, format!("POST {path}"));
        assert_eq!(sent.body, body);
        // The session, the pass and the origin are not the runner's job.
        let headers = sent
            .headers
            .iter()
            .map(|(name, value)| (name.to_lowercase(), &**value));
        let encoding = "application/x-www-form-urlencoded";
        assert_eq!(
            headers.collect::<Vec<_>>(),
            [("content-type".to_owned(), encoding)]
        );
    }
}

/// A form with this in it, and the button "Save".
fn form(fields: &str) -> String {
    format!(
        "<section>\n<h2>Plan</h2>\n<form method=\"post\" action=\"/plan\">\n{fields}\n\
         <button>Save</button>\n</form>\n</section>"
    )
}

fn set(value: &str) -> Value {
    let field = json!({"label": "Field", "value": value});
    json!({"submit": {"form": {"heading": "Plan"}, "fields": [field]}})
}

/// A field, a value for it, and why nobody could set that.
const IMPOSSIBLE: [(&str, &str, &str); 14] = [
    (
        "<label>Field <select name=\"f\"><option>7a</option></select></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <select name=\"f\"><option value=\"7b\">7a</option></select></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <select name=\"f\"><option disabled>7b</option></select></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <select name=\"f\" disabled><option>7b</option></select></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <select name=\"f\" multiple><option>7b</option></select></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <select name=\"f\"><option>7b</option> <option>7b</option></select></label>",
        "7b",
        "ambiguous_target",
    ),
    (
        "<label>Field <input type=\"checkbox\" name=\"f\"></label>",
        "yes",
        "invalid_field_value",
    ),
    (
        "<label>Field <input type=\"file\" name=\"f\"></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <input name=\"f\" disabled></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <input name=\"f\" readonly></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<label>Field <textarea name=\"f\" readonly></textarea></label>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<fieldset disabled><label>Field <input name=\"f\"></label></fieldset>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<fieldset><legend>Field</legend> <label><input type=\"radio\" name=\"f\"> 7a</label></fieldset>",
        "7b",
        "invalid_field_value",
    ),
    (
        "<fieldset><legend>Field</legend> <label><input type=\"radio\" name=\"f\" disabled> 7b</label></fieldset>",
        "7b",
        "invalid_field_value",
    ),
];

#[test]
fn impossible_values_are_refused() {
    for (field, value, reason) in IMPOSSIBLE {
        let refused = (reason.to_owned(), vec![]);
        assert_eq!(step(&form(field), set(value)), refused, "{field}");
    }
    let field = |html: &str, value: &str| {
        let holds = json!({"expect_field": {"label": "Field", "value": value}});
        step(&form(html), holds).0
    };
    let list = "<label>Field <select multiple><option selected>7b</option></select></label>";
    assert_eq!(field(list, "7b"), "invalid_field_value");
    let file = "<label>Field <input type=\"file\"></label>";
    assert_eq!(field(file, ""), "invalid_field_value");
    let checkbox = "<label>Field <input type=\"checkbox\" value=\"yes\" checked></label>";
    assert_eq!(field(checkbox, "yes"), "invalid_field_value");

    let shut = form("").replace("<button>", "<button disabled>");
    for button in [json!({}), json!({"button": "Save"})] {
        let mut submit = json!({"form": {"heading": "Plan"}, "fields": []});
        submit
            .as_object_mut()
            .unwrap()
            .extend(button.as_object().unwrap().clone());
        let refused = ("invalid_field_value".to_owned(), vec![]);
        assert_eq!(step(&shut, json!({"submit": submit})), refused);
    }
}

const TWO_BUTTONS: &str = r#"<label>Day <input name="day"></label>
<button type="button" name="do" value="help">Help</button>
<button name="do" value="keep">Keep</button>
<input type="submit" name="do" value="Drop it">"#;

#[test]
fn a_form_is_the_only_one_in_its_place() {
    let form = "<form method=\"post\" action=\"/a\"><button>Save</button></form>";
    let section = |forms: &str| format!("<section>\n<h2>Plan</h2>\n{forms}\n</section>");
    let row = |forms: &str| format!("<ul><li id=\"assignment-5\">{forms}</li></ul>");
    let two = format!("{form} {form}");
    let itself = form.replace("<form", "<form id=\"assignment-5\"");
    let (plan, id) = (
        json!({"heading": "Plan"}),
        json!({"data_id": "assignment-5"}),
    );
    for (main, target, outcome) in [
        (section(form), &plan, "ok"),
        (section(&two), &plan, "ambiguous_target"),
        (section(""), &plan, "not_found"),
        (row(form), &id, "ok"),
        (row(&two), &id, "ambiguous_target"),
        (itself, &id, "ok"),
        // A field that belongs to no form.
        (
            "<label>Day <input></label>".to_owned(),
            &json!({"label": "Day"}),
            "not_found",
        ),
    ] {
        let submit = json!({"submit": {"form": target, "fields": []}});
        assert_eq!(step(&main, submit).0, outcome, "{target} in {main}");
    }
}

#[test]
fn the_right_button_is_pressed() {
    let two = form(TWO_BUTTONS).replace("<button>Save</button>\n", "");
    let one = form("<label>Day <input name=\"day\"></label> <button type=\"button\">Help</button>");
    let none = one.replace("<button>Save</button>\n", "");
    let twins = form("<button>Save</button>");
    let plan = json!({"heading": "Plan"});
    for (main, form, button, sent) in [
        (&two, &plan, Some("Drop it"), Ok("day=&do=Drop+it")),
        (&two, &json!({"label": "Keep"}), None, Ok("day=&do=keep")),
        // The button that the check asks for goes before the one that found the form.
        (
            &two,
            &json!({"label": "Keep"}),
            Some("Drop it"),
            Ok("day=&do=Drop+it"),
        ),
        (
            &two,
            &json!({"label": "Day"}),
            None,
            Err("ambiguous_target"),
        ),
        (&two, &plan, None, Err("ambiguous_target")),
        (&two, &plan, Some("Burn"), Err("not_found")),
        (&two, &plan, Some("Help"), Err("not_found")),
        (&one, &plan, None, Ok("day=")),
        (&none, &plan, None, Err("not_found")),
        (&twins, &plan, Some("Save"), Err("ambiguous_target")),
    ] {
        let mut submit = json!({"form": form, "fields": []});
        if let Some(button) = button {
            submit["button"] = json!(button);
        }
        let case = submit.to_string();
        let (word, asked) = step(main, json!({"submit": submit}));
        let bodies: Vec<&str> = asked.iter().map(|visit| visit.body.as_str()).collect();
        match sent {
            Ok(body) => assert_eq!((word.as_str(), bodies), ("ok", vec![body]), "{case}"),
            Err(reason) => assert_eq!((word.as_str(), bodies), (reason, vec![]), "{case}"),
        }
    }
}

const TWO_STEPS: &str = r#"<ul>
<li id="assignment-4">Read the chart <label>Done <input type="checkbox" name="a"></label></li>
<li id="assignment-5">Choose a plant <label for="b">Done</label> <label for="b">Ready</label>
<input type="checkbox" id="b" name="b"></li>
</ul>"#;

#[test]
fn one_control_twice_is_a_bad_check() {
    let fields = |first: Value, second: Value| {
        let submit = json!({"form": {"heading": "Plan"}, "fields": [first, second]});
        let site = Arc::new(Site::new().page("/", &form(TWO_STEPS)));
        let steps = json!([{"open": "/"}, {"submit": submit}, {"expect_status": 404}]);
        let check = check(steps);
        let run = run(&site, &check);
        (check, run, site.posts())
    };
    let chart = json!({"label": "Done", "within": {"item": "Read the chart"}, "value": "on"});
    let plant = json!({"label": "Done", "within": {"item": "Choose a plant"}, "value": "on"});
    let same_row = json!({"label": "Done", "within": {"data_id": "assignment-5"}, "value": "on"});
    let ready = json!({"label": "Ready", "value": ""});
    let ready_there = json!({"label": "Ready", "within": {"item": "Choose a plant"}, "value": ""});
    for (first, second) in [(&plant, &same_row), (&ready, &ready_there)] {
        let (_, run, posts) = fields(first.clone(), second.clone());
        let Err(CheckError::BadCheck { why }) = run else {
            panic!("{first} and {second}: {run:?}")
        };
        assert!(why.starts_with("Scene 1, step 2:"), "{why}");
        assert_eq!(posts, []);
    }
    // Two boxes with the same label are fine.
    let (check, run, posts) = fields(chart, plant);
    assert!(run.unwrap().passed(&check));
    assert_eq!(posts[0].body, "a=on&b=on");
}

/// The page of the contract's example `valid-two-groups.json`.
pub const HOW_IT_WENT: &str = r#"
<section>
<h2>How it went</h2>
<form method="post" action="/how-it-went">
<fieldset>
<legend>How hard was it?</legend>
<label><input type="radio" name="hard" value="right"> Just right</label>
<label><input type="radio" name="hard" value="too"> Too hard</label>
</fieldset>
<fieldset>
<legend>Time spent</legend>
<label><input type="radio" name="time" value="short"> Under an hour</label>
<label><input type="radio" name="time" value="long"> Over an hour</label>
</fieldset>
<button>Save answer</button>
</form>
</section>
"#;

/// The page gave one thing two names. Whoever wrote the check can't know that.
#[test]
fn two_names_for_one_control_are_ambiguous() {
    let plant = json!({"label": "Done", "within": {"item": "Choose a plant"}, "value": "on"});
    let ready = json!({"label": "Ready", "value": ""});
    let hard = json!({"label": "How hard was it?", "value": "Just right"});
    let time = json!({"label": "Time spent", "value": "Under an hour"});
    // Easy to get wrong: with the same `name`, both groups are one for a browser.
    let one_group = HOW_IT_WENT.replace("\"time\"", "\"hard\"");
    for (main, heading, first, second) in [
        (&form(TWO_STEPS), "Plan", &plant, &ready),
        (&form(TWO_STEPS), "Plan", &ready, &plant),
        (&one_group, "How it went", &hard, &time),
        (&one_group, "How it went", &time, &hard),
    ] {
        let submit = json!({"form": {"heading": heading}, "fields": [first, second]});
        let site = Arc::new(Site::new().page("/", main));
        let check = check(json!([{"open": "/"}, {"submit": submit}, {"expect_status": 200}]));
        let run = run(&site, &check).unwrap();
        assert_eq!(outcomes(&run), ["ok", "ambiguous_target", "-"], "{submit}");
        assert_eq!(site.posts(), [], "{submit}");
        // Without the wish it is a bad check, as every ambiguous target.
        assert_eq!(run.without_the_wish(&check), CheckWorth::Ambiguous);
    }
}

/// Only the page shows what a field is. What a step chose in a list is no text that it typed.
#[test]
fn what_a_step_chose_was_not_typed() {
    let fields = r#"
<label>Title <input name="t"></label>
<label>Text <textarea name="x"></textarea></label>
<label>Class <select name="c"><option>7a</option></select></label>
<fieldset><legend>Size</legend> <label><input type="radio" name="s"> Small</label></fieldset>
<label>Urgent <input type="checkbox" name="u"></label>"#;
    let links = ["7a", "Small", "on"].map(|text| format!("\n<a href=\"/a\">{text}</a>"));
    let main = form(fields) + &links.concat();
    for (set, text, typed) in [
        (vec![("Title", "7a")], "7a", true),
        (vec![("Text", "7a")], "7a", true),
        (vec![("Title", "7a"), ("Class", "7a")], "7a", true),
        (vec![("Class", "7a"), ("Title", "7a")], "7a", true),
        (vec![("Class", "7a")], "7a", false),
        (vec![("Size", "Small")], "Small", false),
        (vec![("Urgent", "on")], "on", false),
        // The title of something new is no option, so nothing is sent.
        (vec![("Class", "9z")], "9z", false),
        // The form is never sent, because a field is missing. The page still shows the list.
        (vec![("Class", "7a"), ("Missing", "")], "7a", false),
    ] {
        let fields = set.iter();
        let fields = fields.map(|(label, value)| json!({"label": label, "value": value}));
        let fields: Vec<_> = fields.collect();
        let submit = json!({"submit": {"form": {"heading": "Plan"}, "fields": fields}});
        let follow = json!({"follow": {"link": text}});
        let mut document = document(json!([
            {"as": "teacher-1", "steps": [{"open": "/"}, submit]},
            {"as": "pupil-1", "steps": [{"open": "/"}, follow, {"expect_status": 200}]},
        ]));
        document["names"]["links"] = json!([]);
        let site = Site::new().page("/", &main).page("/a", "<p>A</p>");
        let site = Arc::new(site.on("POST /plan", redirect(303, "/")));
        let check = read(document);
        let run = run(&site, &check);
        assert_eq!(
            site.asked().contains(&"GET /a".to_owned()),
            typed,
            "{set:?}"
        );
        match run {
            Ok(run) => assert!(typed && run.passed(&check), "{set:?}: {:?}", outcomes(&run)),
            Err(CheckError::NotTyped { why }) => {
                assert!(
                    !typed && why.starts_with("Scene 2, step 2:"),
                    "{set:?}: {why}"
                );
                assert!(!why.contains('"'), "it repeats a value: {why}");
            }
            Err(error) => panic!("{set:?}: {error}"),
        }
    }
}

#[test]
fn a_form_is_never_sent_again() {
    let seen = "<p>What you sent</p>";
    let too_large = || Err(DialError::TooLarge.into());
    let not_shown = || {
        let why = "a redirect leaves this view".to_owned();
        Err(yours_core::ports::versions::VisitError::NotShown { why })
    };
    for (answer, outcome) in [
        (page(200, format!("<main>{seen}</main>")), "ok"),
        (page(422, format!("<main>{seen}</main>")), "ok"),
        (redirect(303, "/done"), "ok"),
        (redirect(307, "/done"), "request_failed"),
        (redirect(308, "/done"), "request_failed"),
        (lost(), "request_failed"),
        (too_large(), "page_too_large"),
        (not_shown(), "request_failed"),
    ] {
        let site = Site::new().page("/", &form("")).page("/done", seen);
        let submit = json!({"submit": {"form": {"heading": "Plan"}, "fields": []}});
        let sees = json!({"expect_text": {"target": {"page": true}, "contains": "What you sent"}});
        let case = format!("{answer:?}");
        let (words, site) = steps(
            site.on("POST /plan", answer),
            json!([{"open": "/"}, submit, sees]),
        );
        let after = if outcome == "ok" { "ok" } else { "-" };
        assert_eq!(words, ["ok", outcome, after], "{case}");
        assert_eq!(site.posts().len(), 1, "{case}");
        if outcome != "ok" {
            assert_eq!(site.asked().len(), 2, "{case}");
        }
    }
}

#[test]
fn a_form_may_answer_with_302() {
    for status in [301, 302] {
        let site = Site::new()
            .page("/", &form(""))
            .page("/done", "<p>Saved</p>");
        let submit = json!({"submit": {"form": {"heading": "Plan"}, "fields": []}});
        let sees = json!({"expect_text": {"target": {"page": true}, "contains": "Saved"}});
        let (words, site) = steps(
            site.on("POST /plan", redirect(status, "/done")),
            json!([{"open": "/"}, submit, sees]),
        );
        assert_eq!(words, ["ok", "ok", "ok"], "{status}");
        assert_eq!(site.asked(), ["GET /", "POST /plan", "GET /done"]);
    }
}
