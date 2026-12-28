//! Which decisions does the AI name that the words of a wish leave open? The first try of the idea in #179, on the stored
//! builds of `evidence/ten-wishes`. Each decision is a card with steps, and the real check runner plays them.

use crate::notes::Notes;
use crate::stage::{Stage, Wish, app, changed};
use crate::{MODEL, of, paid};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use yours_adapter_llm::{Client, Settings};
use yours_core::access::Role;
use yours_core::formats::check::Check;
use yours_core::ids::Hash;
use yours_core::ports::model::{Model, Question};
use yours_core::ports::versions::{CheckError, CheckRun, StepRun};
use yours_wishes::change::parse;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cards {
    cards: Vec<Card>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Card {
    says: String,
    scenes: Value,
}

fn evidence(path: &str) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evidence/ten-wishes");
    std::fs::read_to_string(folder.join(path)).unwrap()
}

/// The same form as the questions of the builder (`crates/wishes/src/build/question.rs`).
fn input(parts: &[(String, String)]) -> String {
    let mark = Hash::of(json!(parts).to_string().as_bytes());
    let part = |(name, text): &(String, String)| {
        let text = text.trim_end_matches('\n');
        format!("=== {:.16} {name} ===\n{text}\n", mark.as_str())
    };
    parts.iter().map(part).collect()
}

/// The test school as the builder gives it to the AI.
fn school() -> String {
    let school = include_str!("../../../../contracts/seed.json");
    let mut school: Map<String, Value> = serde_json::from_str(school).unwrap();
    school.remove("extras");
    for person in school["people"].as_array_mut().unwrap() {
        person.as_object_mut().unwrap().remove("email");
    }
    Value::Object(school).to_string()
}

fn question(who: &str, wish: &Wish, change: &str) -> Question {
    let part = |name: &str, text: &str| (name.to_owned(), text.to_owned());
    let mut parts = Vec::new();
    if who != "reader" {
        for (path, text) in app() {
            parts.push((format!("THE APP: {path}"), String::from_utf8(text).unwrap()));
        }
    }
    let role = match wish.role {
        Role::Teacher => "teacher",
        Role::Pupil => "pupil",
        Role::Parent => "parent",
        Role::Of(words) => words.as_str(),
    };
    let names = include_str!("../../../../contracts/check/app-names.json");
    parts.extend([
        part("THE TEST SCHOOL", &school()),
        part("KNOWN NAMES", names),
        part("WHO ASKS", role),
        part("THE WISH", &wish.words),
        part("THE CHANGE", change),
    ]);
    // The text of the product (docs/specs/04-wish-builder.md), or one of the two of the first try.
    let (prompt, instructions) = if who == "product" {
        let text = include_str!("../../../../crates/wishes/src/build/prompts/wish-cards-1.md");
        ("wish-cards".to_owned(), text.to_owned())
    } else {
        let text = evidence(&format!("cards/ask-{who}.md"));
        (format!("cards-{who}"), text)
    };
    Question {
        model: MODEL.to_owned(),
        prompt,
        prompt_version: 1,
        instructions,
        input: input(&parts),
        try_number: 1,
        max_answer_tokens: 16_000,
    }
}

/// Every link, heading and label that the steps name. The code is there already, so nobody has to declare them.
fn names_in(steps: &Value, key: &str, found: &mut BTreeSet<String>) {
    match steps {
        Value::Object(fields) => {
            for (name, value) in fields {
                match value.as_str() {
                    Some(text) if name == key || key == "label" && name == "button" => {
                        found.insert(text.to_owned());
                    }
                    _ => names_in(value, key, found),
                }
            }
        }
        Value::Array(all) => all.iter().for_each(|one| names_in(one, key, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn check(scenes: &Value, records: &Value) -> Result<Check, String> {
    let names = |key| {
        let mut found = BTreeSet::new();
        names_in(scenes, key, &mut found);
        found
    };
    let check = json!({
        "version": 1,
        "names": { "links": names("link"), "headings": names("heading"), "labels": names("label"), "records": records },
        "scenes": scenes,
    });
    serde_json::from_value(check).map_err(|error| error.to_string())
}

/// Did every step pass? If not, the first reason.
fn told(run: Result<CheckRun, CheckError>, check: &Check) -> Value {
    match run {
        Ok(run) if run.passed(check) => json!("shown"),
        Ok(run) => {
            let failure = run.steps.iter().find_map(|step| match step {
                StepRun::Failed(failure) => Some(json!(failure)),
                StepRun::Passed | StepRun::NotReached => None,
            });
            json!({ "not shown": failure })
        }
        Err(error) => json!({ "not played": error.to_string() }),
    }
}

/// Names in steps are found wherever they stand, and nothing else is taken for one.
#[test]
fn the_names_of_a_card_come_from_its_steps() {
    let scenes = json!([{ "as": "teacher-1", "steps": [
        { "open": "/" },
        { "follow": { "link": "A link" } },
        { "submit": { "form": { "label": "Save", "within": { "item": "A row" } },
            "fields": [{ "label": "Note", "value": "Hello" }], "button": "Send" } },
        { "expect_text": { "target": { "heading": "A heading" }, "contains": "Words" } },
    ] }]);
    let names = json!(check(&scenes, &json!([])).unwrap().names);
    let wanted = json!({ "links": ["A link"], "headings": ["A heading"], "labels": ["Note", "Save", "Send"], "records": [] });
    assert_eq!(names, wanted);
}

/// The stage of the cards, without the AI: the stored check of a wish is shown with its change, and not without it.
#[tokio::test]
#[ignore = "needs the class app in a container: tests/first-wish.sh stage"]
async fn a_stored_check_is_shown_only_with_its_change() {
    for number in ["1", "9"] {
        let place = format!("run/wish-{number:0>2}");
        let files = changed(&parse(&evidence(&format!("{place}/wish-code-try-1.txt"))).unwrap());
        let own: Value = serde_json::from_str(&evidence(&format!("{place}/check.json"))).unwrap();
        let check = check(&own["scenes"], &own["names"]["records"]).unwrap();
        let wish = Wish::frozen(number);
        let run = Stage::new().await.play(&wish, &files, &check).await;
        assert_eq!(told(run, &check), json!("shown"), "wish {number}");
        let run = Stage::new().await.play(&wish, &[], &check).await;
        assert!(told(run, &check)["not shown"].is_object(), "wish {number}");
    }
}

/// One question about one stored wish, and each card played on the app with the change and without it.
#[tokio::test]
#[ignore = "asks the AI, with the sign-in of this computer: tests/first-wish.sh cards"]
async fn the_cards_of_a_stored_wish() {
    let folder = PathBuf::from(of("FIRST_WISH_FOLDER"));
    let (number, who) = (of("FIRST_WISH_NUMBER"), of("FIRST_WISH_ASKED"));
    let wish = Wish::frozen(&number);
    let place = format!("run/wish-{number:0>2}");
    let answer = evidence(&format!("{place}/wish-code-try-1.txt"));
    let files = changed(&parse(&answer).unwrap());
    let own: Value = serde_json::from_str(&evidence(&format!("{place}/check.json"))).unwrap();
    let client = Client::open(Settings {
        folder: folder.join("client"),
        paid: Some(paid(&folder)),
    });
    let notes = Notes::new(
        client.unwrap(),
        folder.join(format!("wish-{number:0>2}-{who}")),
    );
    let reply = notes.ask(&question(&who, &wish, &answer)).await;
    let mut result = json!({ "wish": number, "asked": who, "question": notes.asked() });
    let cards = reply.map(|reply| serde_json::from_str::<Cards>(&reply.text));
    match &cards {
        Ok(Ok(Cards { cards })) => {
            let mut played = Vec::new();
            for card in cards {
                let mut line = json!({ "says": card.says });
                match check(&card.scenes, &own["names"]["records"]) {
                    Ok(check) => {
                        for (name, files) in [("with the wish", &files[..]), ("without it", &[])] {
                            let run = Stage::new().await.play(&wish, files, &check).await;
                            line[name] = told(run, &check);
                        }
                    }
                    Err(error) => line["not a check"] = json!(error),
                }
                played.push(line);
            }
            result["cards"] = json!(played);
        }
        Ok(Err(error)) => result["not usable"] = json!(error.to_string()),
        Err(_) => {}
    }
    notes.keep("result.json", format!("{result:#}\n").as_bytes());
    println!("{result:#}");
    assert!(cards.is_ok(), "there is no answer");
}
