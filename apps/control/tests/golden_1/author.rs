//! The AI, with answers that were written down before. As the real one, it takes a while, and it learns the
//! family of the wish only from the question.

use crate::app::{FAMILY, FORM};
use crate::trial_saves;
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
pub struct Author {
    pub model: FakeModel,
    /// So long each answer takes.
    takes: Duration,
}

impl Author {
    pub fn new(takes: Duration) -> Self {
        let answers = [("wish-check", check()), ("wish-code", change())];
        let answers = answers.map(|(prompt, text)| Recording::new(prompt, &text).about(WISH));
        let answers = answers.into_iter().chain(trial_saves::answers());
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
