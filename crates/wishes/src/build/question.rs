//! The questions to the AI. The one about the code has a place for the names of a check, and none for the
//! check. The one about cards has none for either.

use super::Settings;
use super::app::Files;
use super::package::Package;
use super::rebuild::as_reply;
use super::steps::Unusable;
use serde_json::{Map, Value, json};
use yours_core::access::Role;
use yours_core::formats::change::Change;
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

const OKAY: Prompt = Prompt {
    name: "wish-okay",
    version: 1,
    text: include_str!("prompts/wish-okay-1.md"),
};

const CHECK: Prompt = Prompt {
    name: "wish-check",
    version: 2,
    text: include_str!("prompts/wish-check-2.md"),
};

const CODE: Prompt = Prompt {
    name: "wish-code",
    version: 3,
    text: include_str!("prompts/wish-code-3.md"),
};

const CARDS: Prompt = Prompt {
    name: "wish-cards",
    version: 1,
    text: include_str!("prompts/wish-cards-1.md"),
};

const PACKAGE_CHECK: Prompt = Prompt {
    name: "app-wish-check",
    version: 1,
    text: include_str!("prompts/app-wish-check-1.md"),
};

const PACKAGE_CODE: Prompt = Prompt {
    name: "app-wish-code",
    version: 1,
    text: include_str!("prompts/app-wish-code-1.md"),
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
fn school() -> Result<String, serde_json::Error> {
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

/// What the app is for, without the part for whoever writes code. All of it if there is no such heading.
fn without_code(about: &str) -> &str {
    let mut end = 0;
    for line in about.split_inclusive('\n') {
        let text = line.trim_start_matches('#');
        if text.len() < line.len() && text.trim() == "How the code is built" {
            return &about[..end];
        }
        end += line.len();
    }
    about
}

/// What the AI hears about the app besides its files, and which instructions go with it.
pub(super) struct Told {
    /// All that the question "Is it okay?" says about the app. `parts` has rows in it.
    about: String,
    parts: Vec<Part>,
    check: &'static Prompt,
    code: &'static Prompt,
    /// `None`: nobody asks what the AI decided.
    cards: Option<&'static Prompt>,
}

impl Told {
    pub(super) fn school() -> Result<Self, serde_json::Error> {
        Ok(Self {
            about: include_str!("prompts/about-class-app.md").to_owned(),
            parts: vec![part("THE TEST SCHOOL", school()?)],
            check: &CHECK,
            code: &CODE,
            cards: Some(&CARDS),
        })
    }

    pub(super) fn package(package: Package) -> Self {
        Self {
            about: without_code(&package.about).to_owned(),
            parts: vec![
                part("ABOUT THE APP", package.about),
                part("THE CONTRACT", package.contract),
                part("THE TEST DATA", package.data),
            ],
            check: &PACKAGE_CHECK,
            code: &PACKAGE_CODE,
            cards: None,
        }
    }

    /// How every question begins.
    fn with(&self, files: &Files) -> Vec<Part> {
        let files = files.iter();
        let files = files.map(|(path, text)| part(&format!("THE APP: {path}"), text));
        files.chain(self.parts.iter().cloned()).collect()
    }
}

fn who(role: Role) -> Part {
    let role = match role {
        Role::Teacher => "teacher",
        Role::Pupil => "pupil",
        Role::Parent => "parent",
        Role::Of(words) => words.as_str(),
    };
    part("WHO ASKS", role)
}

/// All that the AI learns when it says if a wish is okay: no code, no name and no row.
pub(super) struct AboutOkay<'a> {
    pub told: &'a Told,
    pub role: Role,
    /// Of the wishes that this one is built on, the oldest first.
    pub before: &'a [WishWords],
    pub words: &'a WishWords,
}

impl AboutOkay<'_> {
    pub(super) fn question(self, settings: &Settings, try_number: u8) -> Question {
        let mut parts = vec![part("ABOUT THE APP", &self.told.about), who(self.role)];
        if !self.before.is_empty() {
            parts.push(part("THE WISHES BEFORE", json!(self.before)));
        }
        parts.push(part("THE WISH", self.words.as_str()));
        OKAY.question(settings, &parts, try_number)
    }
}

/// All that the writer of the check learns.
pub(super) struct AboutCheck<'a> {
    pub files: &'a Files,
    pub told: &'a Told,
    /// Of the app, in the release that the wish is built on.
    pub known_names: &'a str,
    pub role: Role,
    pub words: &'a WishWords,
    pub last: Option<Unusable>,
}

impl AboutCheck<'_> {
    pub(super) fn question(self, settings: &Settings, try_number: u8) -> Question {
        let mut parts = self.told.with(self.files);
        parts.extend([
            part("KNOWN NAMES", self.known_names),
            who(self.role),
            part("THE WISH", self.words.as_str()),
        ]);
        if let Some(Unusable { answer, why }) = self.last {
            parts.extend(answer.map(|answer| part("YOUR LAST ANSWER", answer)));
            parts.push(part("WHY IT CANNOT BE USED", why));
        }
        self.told.check.question(settings, &parts, try_number)
    }
}

/// All that the writer of the code learns.
pub(super) struct AboutCode<'a> {
    pub files: &'a Files,
    pub told: &'a Told,
    pub names: &'a Names,
    pub family: &'a FamilyId,
    /// `None` in a rebuild: there the old change shows it.
    pub role: Option<Role>,
    pub words: &'a WishWords,
    /// A change that was made for this wish before.
    pub earlier: Option<String>,
    /// What was wrong with it.
    pub happened: Option<String>,
}

impl AboutCode<'_> {
    pub(super) fn question(self, settings: &Settings, try_number: u8) -> Question {
        let names = json!({ "version": 1, "names": self.names });
        let mut parts = self.told.with(self.files);
        parts.extend([part("NAMES", names), part("FAMILY ID", self.family)]);
        parts.extend(self.role.map(who));
        parts.push(part("THE WISH", self.words.as_str()));
        parts.extend(self.earlier.map(|text| part("AN EARLIER CHANGE", text)));
        parts.extend(self.happened.map(|text| part("WHAT HAPPENED", text)));
        self.told.code.question(settings, &parts, try_number)
    }
}

/// All that the AI learns when it says what it decided.
pub(super) struct AboutCards<'a> {
    pub files: &'a Files,
    pub told: &'a Told,
    /// As in the question about the check.
    pub known_names: &'a str,
    pub role: Role,
    pub words: &'a WishWords,
    pub change: &'a Change,
}

impl AboutCards<'_> {
    /// There is only one try.
    /// `None`: the app of a package has no cards.
    pub(super) fn question(self, settings: &Settings) -> Option<Question> {
        let mut parts = self.told.with(self.files);
        parts.extend([
            part("KNOWN NAMES", self.known_names),
            who(self.role),
            part("THE WISH", self.words.as_str()),
            part("THE CHANGE", as_reply(self.change)),
        ]);
        let prompt = self.told.cards?;
        Some(prompt.question(settings, &parts, 1))
    }
}

#[cfg(test)]
mod tests {
    use super::{CHECK, CODE, Prompt};
    use crate::build::answer::Known;
    use crate::change::parse;

    /// The sentences that the prompt doesn't have. Its lines may break anywhere.
    fn missing<'a>(prompt: &Prompt, sentences: &[&'a str]) -> Vec<&'a str> {
        let words: Vec<_> = prompt.text.split_whitespace().collect();
        let text = words.join(" ");
        let sentences = sentences.iter().copied();
        sentences.filter(|it| !text.contains(it)).collect()
    }

    /// 2 of 22 real answers had `CHANGE 2` before their second block.
    #[test]
    fn the_code_prompt_says_that_change_1_stands_once() {
        let with = |line: &str| {
            let first = "CHANGE 1\nNEW pages/a.php\nCONTENT\nEND\n";
            parse(&format!("{first}{line}NEW pages/b.php\nCONTENT\nEND\nDONE"))
        };
        assert!(with("CHANGE 2\n").is_err());
        assert!(with("CHANGE 1\n").is_err());
        assert!(with("").is_ok());
        let sentences = [
            "`CHANGE 1` stands once, as the first line, however many blocks follow.",
            "The 1 is the version of the format and not the number of a block, so it stays 1.",
        ];
        assert_eq!(missing(&CODE, &sentences), [""; 0]);
    }

    /// A check finds a link by its exact text, also by a title that it typed in. The class app itself has an arrow behind one.
    #[test]
    fn the_code_prompt_has_the_rules_about_exact_names_and_titles() {
        let sentences = [
            "Let the text of a declared link, heading, label or button be exactly its name, with nothing added, such as an arrow or a number.",
            "When a page lists things that people make, the title of each is a link with exactly that title.",
        ];
        assert_eq!(missing(&CODE, &sentences), [""; 0]);
    }

    /// The contract for failures has both causes. The AI repairs the wrong thing if it looks for one name twice.
    #[test]
    fn the_code_prompt_has_both_causes_of_an_ambiguous_target() {
        let row = "| `ambiguous_target` | A declared name is there twice, or one control has two of the names |";
        assert_eq!(missing(&CODE, &[row]), [""; 0]);
    }

    /// A rebuild has no such part (`AboutCode::role`).
    #[test]
    fn the_code_prompt_says_that_who_asks_can_be_missing() {
        let sentence = "WHO ASKS: a teacher, a pupil or a parent. The change is for this role. This part can be missing: then AN EARLIER CHANGE shows for whom it is.";
        assert_eq!(missing(&CODE, &[sentence]), [""; 0]);
    }

    /// 6 of 18 real checks opened something by the title that they had typed in, and were refused for it.
    #[test]
    fn the_check_prompt_allows_a_link_by_a_typed_text() {
        let sentences = [
            "Your test can also follow a link by exactly what it typed into a text field before, in the same scene or an earlier one, such as the title of an assignment that it made.",
            "Choose a title that the test school doesn't have, and leave it out of `names`.",
        ];
        assert_eq!(missing(&CHECK, &sentences), [""; 0]);
        // An answer that does so can be used.
        let check = include_str!("../../../../contracts/check/examples/valid-typed-title.json");
        let answer = format!(r#"{{"says":"A pupil opens a new assignment.","check":{check}}}"#);
        assert!(Known::read().unwrap().draft(&answer).is_ok());
    }
}
