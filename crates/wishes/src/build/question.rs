//! The questions to the AI. The one about the code has a place for the names of a check, and none for the
//! check.

use super::Settings;
use super::app::Files;
use serde_json::{Map, Value, json};
use yours_core::formats::check::Names;
use yours_core::ids::{FamilyId, Hash};
use yours_core::ports::model::Question;
use yours_core::version::WishWords;

/// Instructions of ours to the letter. A new text needs a new number.
struct Prompt {
    name: &'static str,
    version: u32,
    text: &'static str,
}

const CODE: Prompt = Prompt {
    name: "wish-code",
    version: 1,
    text: include_str!("prompts/wish-code-1.md"),
};

/// The name of a part and its text. Whatever is not ours goes into one, and never into the instructions.
type Part = (String, String);

fn part(name: &str, text: impl ToString) -> Part {
    (name.to_owned(), text.to_string())
}

impl Prompt {
    fn question(&self, settings: &Settings, parts: &[Part], try_number: u8) -> Question {
        Question {
            model: settings.model.clone(),
            prompt: self.name.to_owned(),
            prompt_version: self.version,
            instructions: self.text.to_owned(),
            input: input(parts),
            try_number,
            max_answer_tokens: settings.max_answer_tokens,
        }
    }
}

/// The mark comes from all parts together. So no text can open a part of its own, and the same parts are
/// the same question to the letter.
fn input(parts: &[Part]) -> String {
    let mark = Hash::of(json!(parts).to_string().as_bytes());
    let mut input = String::new();
    for (name, text) in parts {
        let end = if text.ends_with('\n') { "" } else { "\n" };
        input += &format!("=== {:.16} {name} ===\n{text}{end}", mark.as_str());
    }
    input
}

/// The test school without e-mail addresses and small records.
pub(super) fn school() -> Result<String, serde_json::Error> {
    let school = include_str!("../../../../contracts/seed.json");
    let mut school: Map<String, Value> = serde_json::from_str(school)?;
    school.remove("extras");
    let people = school.get_mut("people").and_then(Value::as_array_mut);
    let people = people.into_iter().flatten();
    for person in people.filter_map(Value::as_object_mut) {
        person.remove("email");
    }
    Ok(Value::Object(school).to_string())
}

/// How both questions begin.
fn app_and_school(files: &Files, school: &str) -> Vec<Part> {
    let files = files.iter();
    let files = files.map(|(path, text)| part(&format!("THE APP: {path}"), text));
    files.chain([part("THE TEST SCHOOL", school)]).collect()
}

/// All that the writer of the code learns.
pub(super) struct AboutCode<'a> {
    pub files: &'a Files,
    pub school: &'a str,
    pub names: &'a Names,
    pub family: &'a FamilyId,
    pub words: &'a WishWords,
    /// A change that was made for this wish before.
    pub earlier: Option<String>,
    /// What was wrong with it.
    pub happened: Option<String>,
}

impl AboutCode<'_> {
    pub(super) fn question(self, settings: &Settings, try_number: u8) -> Question {
        let names = json!({ "version": 1, "names": self.names });
        let mut parts = app_and_school(self.files, self.school);
        parts.extend([
            part("NAMES", names),
            part("FAMILY ID", self.family),
            part("THE WISH", self.words.as_str()),
        ]);
        parts.extend(self.earlier.map(|text| part("AN EARLIER CHANGE", text)));
        parts.extend(self.happened.map(|text| part("WHAT HAPPENED", text)));
        CODE.question(settings, &parts, try_number)
    }
}
