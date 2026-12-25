//! The proof with real forms. A form step names only the first thing that is wrong, and that need not be the label (spec
//! 05, "The proof"). A run that is written by hand can't show that. So here the pages are read and the forms are filled in
//! by the code that the runner of the checks uses.

use crate::labels::{answers, school};
use crate::labels_proof::{
    PARENTS, built, each_try, failures, is_left_behind, on, still_there, updates,
};
use crate::stage::{GOOD, Stage, Without, is_missing};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use yours_core::formats::check::{
    Action, Check, Expectation, FailureReason, LinkTarget, SavedCheck, Step,
};
use yours_core::ports::versions::{CheckError, CheckRun};
use yours_pages::Page;
use yours_steps::{find, form};
use yours_testkit::answers::check_run;

/// The only page of the new app, without any wish. The list of the release says that "Colour" is "Shade" now.
struct NewApp {
    /// What its form is about: the text at a field, and the one on its button.
    field: &'static str,
    button: &'static str,
    /// The same two in another form, above the page.
    elsewhere: &'static str,
}

const NEW_FIELD: NewApp = NewApp {
    field: "Shade",
    button: "Save",
    elsewhere: "Search",
};
const NEW_BUTTON: NewApp = NewApp {
    field: "Note",
    button: "Shade",
    ..NEW_FIELD
};
/// The list is wrong for this page.
const OLD_FIELD: NewApp = NewApp {
    field: "Colour",
    ..NEW_FIELD
};
const OLD_BUTTON: NewApp = NewApp {
    button: "Colour",
    ..NEW_BUTTON
};

impl App for NewApp {
    fn page(&self) -> Page {
        let Self {
            field,
            button,
            elsewhere,
        } = self;
        let html = format!(
            "<!doctype html><header><form method=\"post\" action=\"/\">\
             <label>{elsewhere} <input name=\"words\"></label><button>{elsewhere}</button></form></header>\
             <main><h1>New leaf</h1><form method=\"post\" action=\"/\">\
             <label>Class <select name=\"class\"><option>7A</option><option>7B</option></select></label>\
             <label>Title <input name=\"title\"></label>\
             <label>{field} <input name=\"text\"></label>\
             <button>{button}</button></form></main>"
        );
        yours_pages::read(html.as_bytes()).ok().unwrap()
    }
}

/// An app that has only this page.
pub trait App {
    fn page(&self) -> Page;

    /// As the runner of the checks plays it (`crates/checks`), with the steps that are needed here.
    fn plays(&self, check: &Check) -> Result<CheckRun, CheckError> {
        if check.names.labels.as_slice().is_empty() {
            return is_missing(check);
        }
        let (mut fails, mut typed) = (Vec::new(), BTreeSet::new());
        for (scene_number, scene) in (1..).zip(check.scenes.as_slice()) {
            let (mut page, mut is_over) = (Page::default(), false);
            for (number, step) in (1..).zip(scene.steps.as_slice()) {
                knows_the_link(check, step, &typed)?;
                if let Step::Do(Action::Submit(submit)) = step {
                    let fields = submit.fields.as_slice().iter();
                    typed.extend(fields.map(|field| field.value.as_str()));
                }
                let ends = if is_over {
                    Ok(())
                } else {
                    self.step(&mut page, step)
                };
                if let Err(reason) = ends {
                    fails.push((scene_number, number, reason));
                    is_over = matches!(step, Step::Do(_));
                }
            }
        }
        Ok(check_run(check, &fails).unwrap())
    }

    fn step(&self, page: &mut Page, step: &Step) -> Result<(), FailureReason> {
        let holds = match step {
            Step::Do(action) => {
                match action {
                    Action::Open(_) => {}
                    Action::Follow(link) => {
                        find::address(page, link)?;
                    }
                    Action::Submit(submit) => match form::fill(page, submit, &mut vec![]) {
                        Ok(_) => {}
                        Err(form::NotFilled::Failed(reason)) => return Err(reason),
                        Err(why @ form::NotFilled::FieldTwice(_)) => panic!("{why:?}"),
                    },
                }
                *page = self.page();
                true
            }
            Step::Expect(expectation) => match expectation {
                Expectation::ExpectStatus(_) => true,
                Expectation::ExpectField(field) => form::holds(page, field)?,
                Expectation::ExpectText { target, contains } => {
                    form::text(page, target)?.contains(contains.as_str())
                }
                Expectation::ExpectAbsent { target, text } => {
                    !form::text(page, target)?.contains(text.as_str())
                }
                Expectation::ExpectCount(_)
                | Expectation::ExpectOrder { .. }
                | Expectation::ExpectRecord { .. } => panic!("nobody plays this here: {step:?}"),
            },
        };
        if holds {
            Ok(())
        } else {
            Err(FailureReason::ExpectationFailed)
        }
    }
}

/// The runner takes no check that follows a link whose text is neither declared nor typed by an earlier step.
fn knows_the_link(check: &Check, step: &Step, typed: &BTreeSet<&str>) -> Result<(), CheckError> {
    let Step::Do(Action::Follow(LinkTarget::Link { link, .. })) = step else {
        return Ok(());
    };
    if check.names.links.as_slice().contains(link) || typed.contains(link.as_str()) {
        return Ok(());
    }
    let why = "the link is neither in names nor typed by an earlier step".to_owned();
    Err(CheckError::BadCheck { why })
}

/// How a check sends the form, and how that ends in the new app if the old text is gone there, and if it is not.
struct Sent {
    what: &'static str,
    form: Value,
    gone: Without,
    there: Without,
}

fn typed(label: &str, text: &str) -> Value {
    json!({ "label": label, "value": text })
}

fn save(fields: Value) -> Value {
    json!({ "form": { "label": "Save" }, "fields": fields })
}

fn press(button: &str, fields: Value) -> Value {
    json!({ "form": { "heading": "New leaf" }, "fields": fields, "button": button })
}

/// Only the wish has the choice "Both classes", the field "Group" and the button "Keep as a draft".
fn forms() -> [Sent; 7] {
    let (choice, own) = (typed("Class", "Both classes"), typed("Group", "Fern"));
    let colour = typed("Colour", "green");
    let of_field = |what, form| Sent {
        what,
        form,
        gone: |check| NEW_FIELD.plays(check),
        there: |check| OLD_FIELD.plays(check),
    };
    let of_button = |what, form| Sent {
        what,
        form,
        gone: |check| NEW_BUTTON.plays(check),
        there: |check| OLD_BUTTON.plays(check),
    };
    let by_its_label = json!({ "form": { "label": "Colour" }, "fields": [own] });
    [
        of_field("a choice before it", save(json!([choice, colour]))),
        of_field("a field before it", save(json!([own, colour]))),
        of_field("a field behind it", save(json!([colour, own]))),
        of_field("a button", press("Keep as a draft", json!([colour]))),
        of_field("a field in the form that it finds", by_its_label),
        of_button(
            "a choice, and it is a button",
            press("Colour", json!([choice])),
        ),
        of_button("a field, and it is a button", press("Colour", json!([own]))),
    ]
}

/// What somebody else does afterwards. The new app shows it only with the wish, as the check of every wish has to say.
fn sees_it() -> Value {
    json!([{ "open": "/" }, { "expect_text": { "target": { "page": true }, "contains": "For both" } }])
}

/// The check of `steps` sends this form, and somebody else does the steps `after`.
fn sends(stage: &Stage, form: &Value, after: &Value) {
    let check = stage.version("steps").build.unwrap().check;
    let mut check = serde_json::to_value(&check).unwrap();
    let person = check["scenes"][0]["as"].clone();
    let steps = json!([{ "open": "/" }, { "submit": form }, { "expect_status": 200 }]);
    check["names"]["labels"] = json!(["Group", "Keep as a draft"]);
    check["scenes"] = json!([
        { "as": person, "steps": steps }, { "as": "pupil-3", "steps": after },
    ]);
    let check: SavedCheck = serde_json::from_value(check).unwrap();
    stage.has_check("steps", check);
}

/// The list fits, so the version is built at the first try.
fn comes_along(what: &str, form: &Value, after: &Value, without: Without) {
    for parent in PARENTS {
        let stage = school(&on(parent, &[GOOD]), &[]);
        sends(&stage, form, after);
        answers(&stage, without);
        let program = updates(&stage);
        let failures = failures(&stage);
        assert_eq!(built(&stage), [1], "{what}, on {parent}: {failures:?}");
        assert!(stage.check(&program), "{what}, on {parent}");
        assert_eq!(stage.uses("pupil-1"), "steps, new", "{what}, on {parent}");
    }
}

/// The plain new app doesn't take everything that a check of the wish sends, and that says nothing about the label.
#[test]
fn an_old_label_is_gone_whatever_else_is_wrong_in_the_form() {
    for Sent {
        what, form, gone, ..
    } in forms()
    {
        comes_along(what, &form, &sees_it(), gone);
    }
}

/// What the wish brought itself is missing there too. That doesn't mean that the label is gone.
#[test]
fn an_old_label_is_still_there_whatever_else_is_wrong_in_the_form() {
    for Sent {
        what, form, there, ..
    } in forms()
    {
        for parent in PARENTS {
            let what = format!("{what}, on {parent}");
            let stage = school(&on(parent, &[GOOD; 3]), &[]);
            sends(&stage, &form, &sees_it());
            answers(&stage, there);
            let program = updates(&stage);
            is_left_behind(&stage, &program, &what);
            assert_eq!(failures(&stage), each_try(&still_there("Colour")), "{what}");
        }
    }
}

/// The new text is in the form that the check sends. Nobody has to look at the rest of the page.
#[test]
fn the_old_text_in_another_form_does_not_count() {
    const ALSO_ELSEWHERE: NewApp = NewApp {
        elsewhere: "Colour",
        ..NEW_FIELD
    };
    const BUTTON_ELSEWHERE: NewApp = NewApp {
        elsewhere: "Colour",
        ..NEW_BUTTON
    };
    let choice = typed("Class", "Both classes");
    let field = save(json!([choice, typed("Colour", "green")]));
    comes_along("a field", &field, &sees_it(), |check| {
        ALSO_ELSEWHERE.plays(check)
    });
    let button = press("Colour", json!([choice]));
    comes_along("a button", &button, &sees_it(), |check| {
        BUTTON_ELSEWHERE.plays(check)
    });
}

/// Somebody opens what the form has made by the text that was typed there. A check that types it nowhere can't be used.
#[test]
fn the_steps_after_the_form_know_what_was_typed() {
    let opens = json!([
        { "open": "/" }, { "follow": { "link": "Leaf study" } }, { "expect_status": 200 },
    ]);
    for label in ["Title", "Group"] {
        let form = save(json!([
            typed(label, "Leaf study"),
            typed("Colour", "green")
        ]));
        comes_along(label, &form, &opens, |check| NEW_FIELD.plays(check));
    }
}
