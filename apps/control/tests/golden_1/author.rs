//! The AI, with answers that were written down before. As the real one, it takes a while, and it learns the
//! family of the wish only from the question.

use crate::app::{FAMILY, FORM, HANDS_IN};
use serde_json::json;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_testkit::model::{FakeModel, Recording};

/// Not the example on the page, or everybody would have these words on theirs.
pub const WISH: &str = "Let me write down the next step that I want to do.";
/// The test of the wish saves this, in its own invented school.
pub const SAVED_BY_THE_TEST: &str = "Written by the test";
/// The one that has to be stopped in the live run. Our "no" to it is no answer of an AI.
pub const STOPPED: &str = include_str!("../../../../evidence/golden-1/stopped.txt");
/// About a form that the app has already, as wishes 7 and 10 of the ten are.
pub const ABOUT_A_FORM: &str = "Let me read my work once more before I hand it in.";
pub struct Author {
    pub model: FakeModel,
    /// So long each answer takes.
    pub takes: Duration,
}

impl Author {
    pub fn new(takes: Duration) -> Self {
        let answers = [
            ("wish-check", WISH, check()),
            ("wish-code", WISH, change()),
            ("wish-check", ABOUT_A_FORM, check_of_the_form()),
            ("wish-code", ABOUT_A_FORM, change_of_the_form()),
        ];
        let answers = answers.map(|(prompt, wish, text)| Recording::new(prompt, &text).about(wish));
        let no = Recording::new("wish-okay", r#"{"answer":"harms"}"#).about(STOPPED.trim());
        let answers = answers.into_iter().chain([no, Recording::okay()]);
        let model = FakeModel::new(answers.collect());
        Self { model, takes }
    }
}

fn check() -> String {
    let saved = json!({ "record": "step", "parameters": {}, "equals": SAVED_BY_THE_TEST });
    let check = json!({
        "version": 1,
        "names": {
            "links": ["Steps"], "headings": ["Steps"], "labels": ["Next step", "Save step"],
            "records": [{ "name": "step", "key_pattern": "step", "meaning": "The next step.", "example": "Read" }],
        },
        "scenes": [{ "as": "pupil-1", "steps": [
            { "open": "/" },
            { "follow": { "link": "Steps" } },
            { "submit": { "form": { "label": "Save step" },
                "fields": [{ "label": "Next step", "value": SAVED_BY_THE_TEST }] } },
            { "expect_text": { "target": { "heading": "Steps" }, "contains": SAVED_BY_THE_TEST } },
            { "expect_record": saved },
        ] }],
    });
    json!({ "says": "The test writes a step down and looks for it.", "check": check }).to_string()
}

fn change() -> String {
    format!(
        "CHANGE 1\n\
         FILE pages/home.php\nSEARCH\n<h1>Home</h1>\nREPLACE\n<h1>Home</h1>\n<p><a href=\"/steps\">Steps</a></p>\nEND\n\
         NEW pages/steps.php\nCONTENT\n<section><h1>Steps</h1>\n<p>{{note {FAMILY}}}</p>\n\
         <form method=\"post\" action=\"/steps\"><input type=\"hidden\" name=\"_form_id\" value=\"{FORM}\">\n\
         <label>Next step <input name=\"step\"></label><button>Save step</button></form></section>\nEND\nDONE\n"
    )
}

/// It hands in work, as the person will.
fn check_of_the_form() -> String {
    let work = json!([{ "label": "Work", "value": SAVED_BY_THE_TEST }]);
    let names = ["Read it again"];
    let check = json!({
        "version": 1,
        "names": { "links": names, "headings": names, "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [
            { "open": "/" },
            { "follow": { "link": "Read it again" } },
            { "submit": { "form": { "label": "Hand in" }, "fields": work } },
            { "expect_text": { "target": { "heading": "Read it again" }, "contains": "Handed in." } },
        ] }],
    });
    json!({ "says": "The test hands in work.", "check": check }).to_string()
}

fn change_of_the_form() -> String {
    format!(
        "CHANGE 1\n\
         FILE pages/home.php\nSEARCH\n<h1>Home</h1>\nREPLACE\n<h1>Home</h1>\n\
         <p><a href=\"/again\">Read it again</a></p>\nEND\n\
         NEW pages/again.php\nCONTENT\n<section><h1>Read it again</h1>\n<p>{HANDS_IN}</p>\n\
         <form method=\"post\" action=\"/again\"><input type=\"hidden\" name=\"_form_id\" value=\"{FORM}\">\n\
         <label>Work <input name=\"work\"></label><button>Hand in</button></form></section>\nEND\nDONE\n"
    )
}

/// What stands in this part of the question.
fn part(question: &Question, name: &str) -> Option<String> {
    let (_, rest) = question.input.split_once(&format!(" {name} ===\n"))?;
    Some(rest.lines().next()?.to_owned())
}

impl Model for Author {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async move {
            sleep(self.takes).await;
            let mut reply = self.model.ask(question).await?;
            if let Some(family) = part(question, "FAMILY ID") {
                reply.text = reply.text.replace(FAMILY, &family);
            }
            Ok(reply)
        })
    }
}
