//! A step looks for its row and for its form before it looks for a label, and each of them has to be on the page once. So
//! what is there twice need not be the label (spec 05, "The proof"). A run that is written by hand can't show that, so here
//! the pages are read by the code that the runner of the checks uses, as in `labels_form`.

use crate::labels::{answers, school};
use crate::labels_form::App;
use crate::labels_proof::{
    PARENTS, built, each_try, failures, is_left_behind, on, still_there, updates,
};
use crate::stage::{GOOD, Now, Stage, Without, answer};
use serde_json::{Value, json};
use std::iter::zip;
use yours_core::formats::check::SavedCheck;
use yours_pages::Page;
use yours_testkit::run;

/// What the only page of the new app shows without any wish. The list of the release says that "Colour" is "Shade" now, and
/// it is right where the fields have that text.
struct Shows(String);

impl App for Shows {
    fn page(&self) -> Page {
        let html = format!("<!doctype html><main><h1>Leaves</h1>{}</main>", self.0);
        yours_pages::read(html.as_bytes()).ok().unwrap()
    }
}

fn field(label: &str) -> String {
    format!("<label>{label} <input name=\"text\"></label>")
}

fn form(inside: &str) -> String {
    format!("<form method=\"post\" action=\"/\">{inside}<button>Save</button></form>")
}

/// The new app shows finished work, too, and the wish hides it. So its check knows one row with these words, and with this
/// ID, and here are two.
fn rows(inside: &str) -> String {
    let row = |text| format!("<li id=\"assignment-7\">{text} {inside}</li>");
    format!("<ul>{}{}</ul>", row("Fern"), row("Fern, done"))
}

fn two_rows(label: &str) -> Shows {
    Shows(form(&rows(&field(label))))
}

fn a_form_in_each_row(label: &str) -> Shows {
    Shows(rows(&form(&field(label))))
}

fn two_headings(label: &str) -> Shows {
    let one = format!(
        "<section><h2>New leaf</h2>{}</section>",
        form(&field(label))
    );
    Shows(one.repeat(2))
}

fn two_forms(label: &str) -> Shows {
    let both = form(&field(label)).repeat(2);
    Shows(format!(
        "<section id=\"assignment-7\"><h2>New leaf</h2>{both}</section>"
    ))
}

fn in_a_row(label: &str) -> Value {
    json!({ "label": label, "within": { "item": "Fern" } })
}

/// Types into the field with the old text.
fn sends(form: &Value) -> Value {
    json!({ "submit": { "form": form, "fields": [{ "label": "Colour", "value": "green" }] } })
}

fn sends_in_a_row(form: &Value) -> Value {
    let field = json!({ "label": "Colour", "within": { "item": "Fern" }, "value": "green" });
    json!({ "submit": { "form": form, "fields": [field] } })
}

/// The three ways to look at a field without a change.
fn looks_at(field: &Value) -> [(&'static str, Value); 3] {
    let mut holds = field.clone();
    holds["value"] = "".into();
    [
        ("what it holds", json!({ "expect_field": holds })),
        (
            "what stands there",
            json!({ "expect_text": { "target": field, "contains": "green" } }),
        ),
        (
            "what does not",
            json!({ "expect_absent": { "target": field, "text": "green" } }),
        ),
    ]
}

/// The check of `steps`: each person opens the page and does the steps of one scene.
fn does(stage: &Stage, scenes: &[&[Value]]) {
    let check = stage.version("steps").build.unwrap().check;
    let mut check = serde_json::to_value(&check).unwrap();
    let people = [check["scenes"][0]["as"].clone(), "pupil-3".into()];
    let scenes = zip(people, scenes).map(|(person, its)| {
        let mut steps = vec![json!({ "open": "/" })];
        steps.extend_from_slice(its);
        json!({ "as": person, "steps": steps })
    });
    check["scenes"] = scenes.collect();
    check["names"]["labels"] = json!(["Keep as a draft"]);
    let check: SavedCheck = serde_json::from_value(check).unwrap();
    stage.has_check("steps", check);
}

/// The list fits, so somebody is asked to build the version. Its check finds the place twice without the wish, now with the
/// new text, and that is a question to the owner, as for every wish.
fn is_built(what: &str, scene: &[Value], without: Without) {
    for parent in PARENTS {
        let what = format!("{what}, on {parent}");
        let stage = school(&on(parent, &[GOOD]), &[]);
        does(&stage, &[scene]);
        answers(&stage, without);
        let program = updates(&stage);
        let failures = failures(&stage);
        assert_eq!(built(&stage), [1], "{what}: {failures:?}");
        let question = program.questions().remove(0);
        run(program.updates.owner_says(&answer(&question, true))).unwrap();
        assert_eq!(program.goes_on(), Now::NoUpdate, "{what}");
        assert!(stage.check(&program), "{what}");
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{what}");
    }
}

/// The list is wrong for this page, so no AI is asked, and the owner reads why.
fn stays_behind(what: &str, scenes: &[&[Value]], without: Without) {
    for parent in PARENTS {
        let what = format!("{what}, on {parent}");
        let stage = school(&on(parent, &[GOOD; 3]), &[]);
        does(&stage, scenes);
        answers(&stage, without);
        let program = updates(&stage);
        is_left_behind(&stage, &program, &what);
        assert_eq!(failures(&stage), each_try(&still_there("Colour")), "{what}");
    }
}

/// The page has only "Shade". What it has twice is the row.
#[test]
fn a_row_that_is_there_twice_says_nothing_about_a_label_in_it() {
    let save = json!({ "label": "Save" });
    is_built("the field", &[sends_in_a_row(&save)], |check| {
        two_rows("Shade").plays(check)
    });
    let in_each: Without = |check| a_form_in_each_row("Shade").plays(check);
    is_built("the button", &[sends(&in_a_row("Save"))], in_each);
    let by_the_label = in_a_row("Colour");
    is_built("the label finds the form", &[sends(&by_the_label)], in_each);
    // The check of our wish 2 does it so.
    let both = [sends_in_a_row(&by_the_label)];
    is_built("the field and what finds the form", &both, in_each);
}

/// The page has only "Shade". What it has twice is the form.
#[test]
fn a_form_that_is_there_twice_says_nothing_about_a_label_in_it() {
    let heading = [sends(&json!({ "heading": "New leaf" }))];
    is_built("its heading", &heading, |check| {
        two_headings("Shade").plays(check)
    });
    let two: Without = |check| two_forms("Shade").plays(check);
    is_built("two below one heading", &heading, two);
    is_built(
        "two in one place",
        &[sends(&json!({ "data_id": "assignment-7" }))],
        two,
    );
    is_built("its button", &[sends(&json!({ "label": "Save" }))], two);
}

/// The page has only "Shade". A step that only looks has a row, too.
#[test]
fn a_look_into_a_row_that_is_there_twice_says_nothing_about_the_label() {
    let by_id = json!({ "label": "Colour", "within": { "data_id": "assignment-7" } });
    for (place, field) in [("a row", in_a_row("Colour")), ("an ID", by_id)] {
        for (what, step) in looks_at(&field) {
            is_built(&format!("{what}, in {place}"), &[step], |check| {
                two_rows("Shade").plays(check)
            });
        }
    }
}

/// Nothing else in these steps can be there twice: they have no row, and what finds the form is the label itself.
#[test]
fn an_old_label_that_is_there_twice_is_still_there() {
    let colour = json!({ "label": "Colour" });
    let finds = json!({ "submit": { "form": colour, "fields": [] } });
    let pages: [(&str, Without); 2] = [
        ("in one form", |check| two_rows("Colour").plays(check)),
        ("in two forms", |check| two_forms("Colour").plays(check)),
    ];
    for (place, without) in pages {
        for (what, step) in looks_at(&colour) {
            stays_behind(&format!("{what}, {place}"), &[&[step]], without);
        }
        for (what, step) in [
            ("types into it", sends(&colour)),
            ("finds it", finds.clone()),
        ] {
            stays_behind(&format!("{what}, {place}"), &[&[step]], without);
        }
    }
}

/// The label has found the form, so it is there. Only the row of the field in it is there twice, and that is looked for later.
#[test]
fn an_old_label_that_finds_its_form_is_still_there_whatever_comes_after_it() {
    let in_a_row = sends_in_a_row(&json!({ "label": "Colour" }));
    stays_behind("types into a row", &[&[in_a_row]], |check| {
        Shows(form(&(field("Colour") + &rows("")))).plays(check)
    });
}

/// A row counts as before if it is there once.
#[test]
fn an_old_label_in_a_row_that_is_there_once_is_still_there() {
    let within = json!({ "item": "done" });
    let field = json!({ "label": "Colour", "within": within });
    let without: Without = |check| two_rows("Colour").plays(check);
    for (what, step) in looks_at(&field) {
        stays_behind(what, &[&[step]], without);
    }
    let typed = json!({ "label": "Colour", "within": within, "value": "green" });
    let form = json!({ "submit": { "form": { "label": "Save" }, "fields": [typed] } });
    stays_behind("types into it", &[&[form]], without);
}

/// A step that says nothing is no "gone" for the whole check.
#[test]
fn another_step_can_still_find_the_old_label() {
    let without: Without = |check| {
        let Shows(new) = two_rows("Shade");
        Shows(new + &field("Colour")).plays(check)
    };
    let [(_, looks), ..] = looks_at(&json!({ "label": "Colour" }));
    let [(_, in_a_row), ..] = looks_at(&in_a_row("Colour"));
    stays_behind("the next step", &[&[in_a_row, looks.clone()]], without);
    // After a form that can't be sent, this person is through.
    let form = sends_in_a_row(&json!({ "label": "Save" }));
    stays_behind("the next person", &[&[form], &[looks]], without);
}
