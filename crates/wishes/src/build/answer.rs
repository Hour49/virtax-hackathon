//! The first answer of the AI: a check, a "no", or a reason why it cannot be used.

use super::frozen::Draft;
use super::package::Package;
use super::steps::Stop;
use super::{No, NotUsable};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::slice;
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::formats::check::{Check, Names, SavedCheck, Step};
use yours_core::formats::release::LabelRename;
use yours_core::ids::PersonId;
use yours_core::text::{Few, Text};

/// The names of the app in its first release. A later one can rename labels.
const KNOWN_NAMES: &str = include_str!("../../../../contracts/check/app-names.json");

const SHAPE: &str = r#"The answer needs "says" with 1 to 600 characters and "check", or "no" with one of the eight words."#;

const LOOK_AT: &str = r#""look_at" has to be a text from KNOWN NAMES, letter for letter."#;

/// What an answer is held against.
#[derive(Clone)]
pub(super) struct Known {
    /// `app_names` as the questions have them.
    names: String,
    app_names: AppNames,
    /// The labels that have another text in this release.
    renames: Vec<LabelRename>,
    /// The words of each person's name and of each assignment's title. In a name of the check, they would
    /// tell the writer of the code what the test expects. On a card, they would be about nobody that its reader knows.
    /// Each has at least one word.
    answers: Vec<Vec<String>>,
    /// What each person of the test data is.
    roles: BTreeMap<PersonId, Role>,
    /// What the questions call this data.
    data: &'static str,
}

/// As in the file, also in this order.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AppNames {
    links: Vec<Label>,
    headings: Vec<Label>,
    labels: Vec<Label>,
}

/// Every field that an answer can have. They mean something in two combinations only.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    says: Option<Text<600>>,
    check: Option<Value>,
    no: Option<String>,
    look_at: Option<Label>,
}

impl Known {
    pub(super) fn read() -> Result<Self, serde_json::Error> {
        // With types, so that a seed of another form is an error and does not switch the rule off.
        #[derive(Deserialize)]
        struct School {
            people: Vec<Person>,
            assignments: Vec<Assignment>,
        }
        #[derive(Deserialize)]
        struct Person {
            id: PersonId,
            name: String,
            role: Role,
        }
        #[derive(Deserialize)]
        struct Assignment {
            title: String,
        }
        let school = include_str!("../../../../contracts/seed.json");
        let school: School = serde_json::from_str(school)?;
        let people = school.people.iter().map(|person| person.name.as_str());
        let titles = school.assignments.iter().map(|one| one.title.as_str());
        let roles = school.people.iter().map(|one| (one.id.clone(), one.role));
        Self::with(KNOWN_NAMES, people, titles, roles.collect(), "test school")
    }

    /// For the app of a package.
    pub(super) fn of(package: &Package) -> Result<Self, serde_json::Error> {
        let people = package.people.iter();
        let roles = people.map(|one| (one.id.clone(), one.role));
        let names = package.people.iter().map(|one| one.name.as_str());
        let titles = package.titles.iter().map(String::as_str);
        Self::with(&package.names, names, titles, roles.collect(), "test data")
    }

    fn with<'a>(
        app_names: &str,
        people: impl Iterator<Item = &'a str>,
        titles: impl Iterator<Item = &'a str>,
        roles: BTreeMap<PersonId, Role>,
        data: &'static str,
    ) -> Result<Self, serde_json::Error> {
        let people = people.flat_map(str::split_whitespace);
        let answers = people.chain(titles).map(words);
        Ok(Self {
            names: app_names.to_owned(),
            app_names: serde_json::from_str(app_names)?,
            renames: vec![],
            roles,
            answers: answers.filter(|words| !words.is_empty()).collect(),
            data,
        })
    }

    /// The same for a wish on the release with this list. If it renames nothing, the names stay the file to the letter:
    /// another question would cost again.
    pub(super) fn in_release(&self, renames: Vec<LabelRename>) -> Result<Self, serde_json::Error> {
        let mut now = self.clone();
        for label in &mut now.app_names.labels {
            if let Some(rename) = renames.iter().find(|rename| rename.from == *label) {
                label.clone_from(&rename.to);
            }
        }
        if now.app_names != self.app_names {
            now.names = serde_json::to_string_pretty(&now.app_names)?;
        }
        Ok(Self { renames, ..now })
    }

    /// For the part KNOWN NAMES of a question.
    pub(super) fn names(&self) -> &str {
        &self.names
    }

    pub(super) fn role(&self, person: &PersonId) -> Option<Role> {
        self.roles.get(person).copied()
    }

    /// Is a person of the test school or the title of an assignment in it?
    pub(super) fn names_somebody(&self, text: &str) -> bool {
        let words = words(text);
        let mut answers = self.answers.iter();
        answers.any(|answer| words.windows(answer.len()).any(|some| some == answer))
    }

    /// A "no" ends the wish, so it comes as `Stop::No`.
    pub(super) fn draft(&self, answer: &str) -> Result<Draft, Stop> {
        let object: Map<String, Value> = serde_json::from_str(answer)
            .map_err(|error| NotUsable(format!("The answer is not one JSON object: {error}.")))?;
        let shape = || NotUsable(SHAPE.to_owned());
        let form = serde_json::from_value(Value::Object(object)).map_err(|_| shape())?;
        match form {
            Form {
                says: Some(says),
                check: Some(check),
                no: None,
                look_at: None,
            } => {
                let check = read_check(check)?;
                self.hides_nothing(&check.names)?;
                let check = self.with_todays_labels(check)?;
                let says = says.into();
                Ok(Draft { says, check })
            }
            Form {
                says: None,
                check: None,
                no: Some(word),
                look_at,
            } => Err(self.no(&word, look_at).map_or_else(Stop::from, Stop::No)),
            _ => Err(shape().into()),
        }
    }

    /// Only these eight words. The other ends of a wish are ours to say.
    fn no(&self, word: &str, look_at: Option<Label>) -> Result<No, NotUsable> {
        Ok(match (word, look_at) {
            ("already", Some(look_at)) if self.app_names.contain(&look_at) => {
                No::Already { look_at }
            }
            ("already", Some(_)) => return Err(NotUsable(LOOK_AT.to_owned())),
            ("other_people", None) => No::OtherPeople,
            ("shared_data", None) => No::SharedData,
            ("at_a_time", None) => No::AtATime,
            ("scripts", None) => No::Scripts,
            ("outside", None) => No::Outside,
            ("only_looks", None) => No::OnlyLooks,
            ("no_change", None) => No::NoChange,
            _ => return Err(NotUsable(SHAPE.to_owned())),
        })
    }

    /// Without the wish, a step that looks for an old label fails as if the wish were missing. So the check would be
    /// locked, and no code could pass it.
    fn with_todays_labels(&self, mut check: Check) -> Result<Check, NotUsable> {
        for rename in &self.renames {
            let LabelRename { from, to, .. } = rename;
            if changes(rename, &check) {
                return Err(NotUsable(format!(
                    "The label \"{from}\" is neither in KNOWN NAMES nor in names. The app calls it \"{to}\" now."
                )));
            }
            let back = LabelRename {
                from: to.clone(),
                to: from.clone(),
                ..rename.clone()
            };
            // The AI needn't declare what is in KNOWN NAMES. The check runner knows only the names of the first release.
            if changes(&back, &check) {
                let mut labels = Vec::from(check.names.labels);
                labels.push(to.clone());
                check.names.labels = Few::new(labels)
                    .map_err(|_| NotUsable(format!("With \"{to}\", names has over 32 labels.")))?;
            }
        }
        Ok(check)
    }

    /// The writer of the code gets the names of the check, so no answer may stand in one of them.
    fn hides_nothing(&self, names: &Names) -> Result<(), NotUsable> {
        let names = json!(names);
        let mut all = Vec::new();
        texts(&names, &mut all);
        match all.into_iter().find(|text| self.names_somebody(text)) {
            None => Ok(()),
            Some(text) => Err(NotUsable(format!(
                "\"{text}\" in names shows what the test expects. Choose a name without people and \
                 titles from the {}.",
                self.data
            ))),
        }
    }
}

impl AppNames {
    fn contain(&self, text: &Label) -> bool {
        let lists = [&self.links, &self.headings, &self.labels];
        lists.iter().any(|names| names.contains(text))
    }
}

/// Would an update with this entry change the check? Only if a step looks for the old text, and the check doesn't
/// declare it: a label that it declares is its own. An error comes only after such a step.
fn changes(rename: &LabelRename, check: &Check) -> bool {
    let changed = SavedCheck::from(check.clone()).for_release(slice::from_ref(rename));
    changed.map_or(true, |changed| !changed.labels().is_empty())
}

/// Core reads the document as a whole and cannot say which step is wrong. So each step is read alone
/// first.
fn read_check(check: Value) -> Result<Check, NotUsable> {
    fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
        let list = value.get(name).and_then(Value::as_array);
        list.map(Vec::as_slice).unwrap_or_default()
    }
    for (scene, one) in (1_u32..).zip(list(&check, "scenes")) {
        for (number, step) in (1_u32..).zip(list(one, "steps")) {
            if Step::deserialize(step).is_err() {
                let step: String = step.to_string().chars().take(200).collect();
                return Err(NotUsable(format!(
                    "Scene {scene}, step {number} is not one of the ten steps, or a field in it is \
                     wrong: {step}."
                )));
            }
        }
    }
    serde_json::from_value(check)
        .map_err(|error| NotUsable(format!("The check breaks the format: {error}.")))
}

/// In small letters, because the name of a record can have no others.
fn words(text: &str) -> Vec<String> {
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.filter(|word| !word.is_empty());
    words.map(str::to_lowercase).collect()
}

/// Every text in it, also the names of fields.
fn texts<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
        Value::Object(fields) => {
            for (name, value) in fields {
                found.push(name);
                texts(value, found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The name of a record, its key and the field names of its example have small letters only.
    #[test]
    fn a_person_or_a_title_is_found_in_every_part_of_the_names() {
        let known = Known::read().unwrap();
        let names = |heading: &str, name: &str, key: &str, field: &str| {
            let record = json!({
                "name": name, "key_pattern": key, "meaning": "What was noted.", "example": { field: true },
            });
            let names =
                json!({ "links": [], "headings": [heading], "labels": [], "records": [record] });
            known.hides_nothing(&serde_json::from_value(names).unwrap())
        };
        // A person's ID is no name, and an example can need its shape. Half a title is none.
        let fine = names("Read a chart: 7b", "note", "pupil-{pupil}", "pupil-1");
        assert_eq!(fine, Ok(()));
        for (found, text) in [
            (names("ANA, 7a", "note", "note", "done"), "ANA, 7a"),
            (
                names("About Vale, O", "note", "vale-o.vale", "done"),
                "vale-o.vale",
            ),
            (
                names("Notes", "ana_is_behind", "note", "done"),
                "ana_is_behind",
            ),
            (names("Notes", "note", "lina.{n}", "done"), "lina.{n}"),
            (
                names("Notes", "note", "note", "measure a shadow"),
                "measure a shadow",
            ),
        ] {
            let Err(NotUsable(why)) = found else {
                panic!("{text} is not found")
            };
            assert!(why.starts_with(&format!("\"{text}\" in names")), "{why}");
        }
    }

    /// With `updated`, a person would ask again and again, and pay each time.
    #[test]
    fn the_ai_cannot_end_a_wish_with_our_own_words() {
        let known = Known::read().unwrap();
        for word in ["no_check", "no_answer", "no_code", "updated", "owner"] {
            let answer = json!({ "no": word }).to_string();
            let Err(Stop::Unusable(NotUsable(why))) = known.draft(&answer) else {
                panic!("{word} ends the wish")
            };
            assert_eq!(why, SHAPE);
        }
    }
}
