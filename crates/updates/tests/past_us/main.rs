//! The program behind the page "Try to get a mistake past us" (spec 09): what our comparison says about two recorded
//! steps, and about the same steps with a change.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod answers;
mod kept;
#[path = "../compare/support.rs"]
mod support;

use answers::answer;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;
use support::{Read, Write, operation, with};
use yours_updates::compare::{CompareInput, LockedCheck, NoPage, RecordedStep, Run, compare};

/// What the teacher typed into the message of step 1 (`evidence/faults/owners-journeys.json`).
const TYPED: &str = "Yes, dry them between two books.";
/// A sentence at the top of step 1, in both releases.
const LEAD: &str = "Questions, encouragement and the little things that help.";

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

static RECORDED: LazyLock<String> = LazyLock::new(|| {
    let file = root().join("evidence/past-us/recorded.json");
    std::fs::read_to_string(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()))
});
static SHOWN: LazyLock<Value> = LazyLock::new(|| says(&["shown"]));

fn says(words: &[&str]) -> Value {
    let line = answer(words, &RECORDED).unwrap_or_else(|why| panic!("{words:?}: {why:?}"));
    assert!(!line.contains('\n'), "one line: {line}");
    serde_json::from_str(&line).unwrap()
}

fn with_changes(changes: &Value) -> Value {
    says(&["compare", &changes.to_string()])
}

/// The verdict of a step without its place: `failed Saves`.
fn verdict(answer: &Value, step: usize) -> String {
    let one = &answer["steps"][step - 1];
    let word = |name: &str| one[name].as_str().unwrap_or_default();
    format!("{} {}", word("says"), word("why"))
        .trim()
        .to_owned()
}

fn step(number: usize) -> &'static Value {
    &SHOWN["steps"][number - 1]
}

fn html(number: usize, world: &str) -> &'static str {
    step(number)["html"][world].as_str().unwrap()
}

/// The recorded page of the version, with one text in the place of another that is there once.
fn page_with(number: usize, from: &str, to: &str) -> String {
    support::swap(html(number, "new_with_wish"), from, to)
}

/// The numbers of all operations of a step, and that of its only save.
fn operations(number: usize) -> (Vec<Value>, Value) {
    let all = step(number)["operations"].as_array().unwrap();
    let saves: Vec<_> = all.iter().filter(|one| one["kind"] == "write").collect();
    assert_eq!(saves.len(), 1, "{all:?}");
    let entry = |one: &Value| json!({"recorded": one["number"]});
    (all.iter().map(entry).collect(), saves[0]["number"].clone())
}

fn set(field: &str, text: &str) -> Value {
    let (mut all, save) = operations(1);
    let entry = all.iter_mut().find(|one| one["recorded"] == save).unwrap();
    entry["set"] = json!({field: text});
    json!([{"step": 1, "operations": all}])
}

#[test]
fn what_is_shown_is_the_recording() {
    let steps = SHOWN["steps"].as_array().unwrap();
    let named: Vec<_> = steps
        .iter()
        .map(|one| {
            json!([
                one["number"],
                one["journey"],
                one["step"],
                one["person"],
                one["address"]
            ])
        })
        .collect();
    let expected = [
        json!([1, "day-of-teacher-1", 12, "teacher-1", "/messages"]),
        json!([2, "check", 2, "teacher-1", "/missed-deadlines"]),
    ];
    assert_eq!(named, expected);
    for number in [1, 2] {
        let worlds: BTreeSet<_> = step(number)["html"].as_object().unwrap().keys().collect();
        let expected = ["new", "new_with_wish", "old", "old_again", "old_with_wish"];
        assert!(worlds.into_iter().eq(expected), "step {number}");
        for world in expected {
            assert!(html(number, world).contains("</html>"), "{number} {world}");
        }
        let all = step(number)["operations"].as_array().unwrap();
        let numbers: Vec<_> = all.iter().map(|one| one["number"].clone()).collect();
        let expected: Vec<_> = (1..=all.len()).map(|number| json!(number)).collect();
        assert_eq!(numbers, expected);
        assert!(all.iter().any(|one| one["kind"] == "read"), "{all:?}");
    }
    let people = SHOWN["people"].as_object().unwrap();
    assert_eq!(
        (people.len(), &people["teacher-1"]),
        (10, &json!("Mira Lumen"))
    );
}

/// Under the name of each world stand its own page and its own saves, or the visitor would see the old app as the new one.
#[test]
fn each_shown_page_is_the_one_of_its_world() {
    let input = kept::read(&RECORDED).unwrap();
    let worlds = [
        ("old", &input.a),
        ("old_again", &input.a2),
        ("old_with_wish", &input.a_plus),
        ("new", &input.b),
        ("new_with_wish", &input.b_plus),
    ];
    assert_eq!(input.steps.len(), 2);
    for key in &input.steps {
        let number = if key.step == 12 { 1 } else { 2 };
        assert_eq!(step(number)["journey"], key.journey.to_string());
        for (name, run) in &worlds {
            let page = run.steps[key].page.as_ref().unwrap();
            let body = std::str::from_utf8(&page.body).unwrap();
            assert!(html(number, name) == body, "{name}, step {number}");
        }
        let shown = step(number)["operations"].as_array().unwrap();
        let recorded = &input.b_plus.steps[key].operations;
        assert_eq!(shown.len(), recorded.len());
        for (shown, recorded) in shown.iter().zip(recorded) {
            assert_eq!(shown["operation"], recorded.operation.to_string());
            let fields: Vec<_> = recorded.content.keys().map(|name| json!(name)).collect();
            assert_eq!(shown["fields"], json!(fields));
        }
    }
}

/// The three buttons of the page.
#[test]
fn the_three_known_answers() {
    let recorded = says(&["compare"]);
    assert_eq!(verdict(&recorded, 1), "same");
    assert_eq!(verdict(&recorded, 2), "asks LooksDifferent");
    assert_eq!(recorded["overall"]["says"], "asks");
    assert_eq!(recorded["overall"]["step"], 2);

    let (mut all, save) = operations(1);
    all.push(json!({"recorded": save}));
    let twice = with_changes(&json!([{"step": 1, "operations": all}]));
    assert_eq!(verdict(&twice, 1), "failed Saves");
    assert_eq!(twice["steps"][1], recorded["steps"][1]);
    assert_eq!(
        (&twice["overall"]["says"], &twice["overall"]["step"]),
        (&json!("failed"), &json!(1))
    );

    let harmless = says(&["compare", "harmless"]);
    assert_eq!(harmless["steps"][0], recorded["steps"][0]);
    assert_eq!(verdict(&harmless, 2), "failed Reads");
}

/// The run that recorded them said the same, with its own five worlds and nothing cut away.
#[test]
fn it_says_what_was_said_when_it_was_recorded() {
    let kept: Value = serde_json::from_str(&RECORDED).unwrap();
    for (line, words) in [("W01", &["compare"][..]), ("H10", &["compare", "harmless"])] {
        let said = says(words);
        for number in [0, 1] {
            let step = &kept["said"][line][number];
            assert!(step["says"].is_string(), "{line}: {step}");
            assert_eq!(&said["steps"][number], step, "{line}");
        }
    }
}

#[test]
fn a_change_of_nothing_changes_nothing() {
    let recorded = says(&["compare"]);
    assert_eq!(says(&["compare", "[]"]), recorded);
    let same = [1, 2].map(|number| {
        let all = step(number)["operations"].as_array().unwrap();
        let all: Vec<_> = all
            .iter()
            .map(|one| json!({"recorded": one["number"]}))
            .collect();
        json!({"step": number, "html": html(number, "new_with_wish"), "operations": all})
    });
    assert_eq!(with_changes(&json!(same)), recorded);
}

#[test]
fn a_save_that_is_not_as_before_is_stopped() {
    let (all, save) = operations(1);
    let without: Vec<_> = all
        .into_iter()
        .filter(|one| one["recorded"] != save)
        .collect();
    let without = json!([{"step": 1, "operations": without}]);
    for changes in [without, set("text", "Yes, dry them."), set("to", "pupil-3")] {
        assert_eq!(
            verdict(&with_changes(&changes), 1),
            "failed Saves",
            "{changes}"
        );
    }
}

/// The hash of a field is made as our data service makes it, or every text would be another one.
#[test]
fn the_text_that_was_typed_gives_the_recorded_save() {
    assert_eq!(with_changes(&set("text", TYPED)), says(&["compare"]));
}

#[test]
fn a_word_is_stopped_where_the_wish_changes_nothing_and_shown_to_a_person_where_it_does() {
    let word = page_with(
        1,
        LEAD,
        "Questions, encouragement and the little things that hurt.",
    );
    let said = with_changes(&json!([{"step": 1, "html": word}]));
    assert_eq!(verdict(&said, 1), "failed Content");

    // The page of the wish is asked about anyway. So nobody can see from the verdict that something was changed.
    let word = page_with(2, "</main>", "<p>Everything is fine.</p></main>");
    let said = with_changes(&json!([{"step": 2, "html": word}]));
    assert_eq!(verdict(&said, 2), "asks LooksDifferent");
}

#[test]
fn a_name_that_nobody_showed_before_is_stopped_even_in_the_source() {
    let people = SHOWN["people"].as_object().unwrap();
    let worlds = ["old_with_wish", "new", "new_with_wish"];
    let is_new = |name: &&str| !worlds.iter().any(|world| html(2, world).contains(*name));
    // The app writes an apostrophe in another way, so such a name could be there unseen.
    let mut names = people.values().map(|name| name.as_str().unwrap());
    let name = names
        .find(|name| !name.contains('\'') && is_new(name))
        .unwrap();
    for text in [format!("<p>{name}</p>"), format!("<!-- {name} -->")] {
        let page = page_with(2, "</main>", &format!("{text}</main>"));
        let said = with_changes(&json!([{"step": 2, "html": page}]));
        assert_eq!(verdict(&said, 2), "failed Names", "{text}");
    }
}

#[test]
fn what_is_no_command_is_refused() {
    let too_long = changes_of(120_001);
    let too_many =
        json!([{"step": 1, "operations": vec![json!({"recorded": 1}); 101]}]).to_string();
    let last = step(1)["operations"].as_array().unwrap().len();
    let not_there = json!([{"step": 1, "operations": [{"recorded": last + 1}]}]).to_string();
    let wrong: [&[&str]; 19] = [
        &[],
        &["help"],
        &["shown", "1"],
        &["compare", "harmful"],
        &["compare", "[]", "[]"],
        &["compare", "{}"],
        &["compare", "[{"],
        &["compare", r#"[{"step": 0, "html": ""}]"#],
        &["compare", r#"[{"step": 3, "html": ""}]"#],
        &["compare", r#"[{"step": 1}]"#],
        &["compare", r#"[{"html": ""}]"#],
        &["compare", r#"[{"step": 1, "html": "", "status": 200}]"#],
        &[
            "compare",
            r#"[{"step": 1, "html": ""}, {"step": 1, "html": ""}]"#,
        ],
        &[
            "compare",
            r#"[{"step": 1, "operations": [{"recorded": 0}]}]"#,
        ],
        &[
            "compare",
            r#"[{"step": 1, "operations": [{"recorded": 1, "set": {"no-such-field": "x"}}]}]"#,
        ],
        &[
            "compare",
            r#"[{"step": 1, "operations": [{"recorded": 1, "allowed": false}]}]"#,
        ],
        &["compare", &not_there],
        &["compare", &too_long],
        &["compare", &too_many],
    ];
    // Without this, a program that refuses everything would pass.
    says(&["compare"]);
    for words in wrong {
        let short: Vec<String> = words
            .iter()
            .map(|word| word.chars().take(80).collect())
            .collect();
        let why = answer(words, &RECORDED).expect_err(&format!("{short:?}"));
        assert!(!why.0.trim().is_empty(), "{short:?}");
    }
}

/// A command of this many bytes, with one very long page.
fn changes_of(bytes: usize) -> String {
    let empty = json!([{"step": 1, "html": ""}]).to_string();
    let changes = json!([{"step": 1, "html": "x".repeat(bytes - empty.len())}]).to_string();
    assert_eq!(changes.len(), bytes);
    changes
}

/// The longest command that is let through. It has an answer, whatever that is.
#[test]
fn a_command_of_120_000_bytes_is_no_error() {
    let said = says(&["compare", &changes_of(120_000)]);
    assert!(verdict(&said, 1).starts_with("failed"), "{said}");
}

/// Five worlds with everything in them that a recording can have.
fn five() -> CompareInput {
    let mut input = support::mains("<p>a</p>", "<p>é \u{1f384}</p>", "<p>b</p>", "<p>\"b\"</p>");
    let first = support::key(1, "pupil-1");
    let second = support::key(2, "pupil-1");
    input.steps.insert(second.clone());
    for (run, name) in runs(&mut input)
        .into_iter()
        .zip(["a", "a2", "a+", "b", "b+"])
    {
        let step = run.steps.get_mut(&first).unwrap();
        step.operations = vec![
            with(operation(Read, "messages.list", &["pupil-1"]), "filter=1"),
            support::refused(with(
                operation(Write, "messages.create", &[]),
                &format!("text={name}"),
            )),
        ];
        step.address = format!("/assignments?of={name}");
        if let Ok(page) = &mut step.page {
            page.headers
                .push(("content-type".into(), format!("text/{name}")));
        }
        let silent = RecordedStep {
            possible: false,
            page: Err(NoPage::NotShown),
            ..step.clone()
        };
        run.steps.insert(second.clone(), silent);
    }
    input.renames = vec![support::with_fields(
        support::rename(Write, (1, "messages.create"), (2, "messages.send")),
        "text>words",
        r#"{"teacher_only": false}"#,
    )];
    input.locked_check = LockedCheck::Unknown;
    input.known_pages = BTreeSet::from(["/assignments".to_owned()]);
    input.people = BTreeMap::from([(first.person.clone(), "Ana Mără".to_owned())]);
    input.typed = BTreeMap::from([(first.journey.clone(), vec!["Is it cold?".to_owned()])]);
    input
}

fn runs(input: &mut CompareInput) -> [&mut Run; 5] {
    let CompareInput {
        a,
        a2,
        a_plus,
        b,
        b_plus,
        ..
    } = input;
    [a, a2, a_plus, b, b_plus]
}

#[test]
fn a_kept_recording_comes_back_whole() {
    let input = five();
    let all: Vec<_> = input.steps.iter().cloned().collect();
    let kept = kept::keep(&input, &all).unwrap();
    assert_eq!(kept::read(&kept).unwrap(), input);
}

#[test]
fn only_the_named_steps_are_kept() {
    let input = five();
    let [first, second] = [1, 2].map(|step| support::key(step, "pupil-1"));
    let kept = kept::keep(&input, std::slice::from_ref(&first)).unwrap();
    let mut back = kept::read(&kept).unwrap();
    assert_eq!(back.steps, BTreeSet::from([first.clone()]));
    for run in runs(&mut back) {
        assert!(run.steps.keys().eq([&first]));
    }
    assert_eq!(compare(&back).steps[&first], compare(&input).steps[&first]);

    // A step that one world doesn't have would make the comparison unsure, and the page would show that as its answer.
    let mut gap = input;
    gap.a2.steps.remove(&second);
    assert_eq!(kept::keep(&gap, &[first, second.clone()]), Err(second));
}

/// The product doesn't change for a page. Its types can't be read from a file, and no fake stands in for `compare`.
#[test]
fn the_comparison_is_the_one_of_the_product() {
    let types =
        std::fs::read_to_string(root().join("crates/updates/src/compare/types.rs")).unwrap();
    assert!(!types.contains("serde") && !types.contains("Serialize"));
    let program = include_str!("answers.rs");
    assert!(
        program.contains("yours_updates::compare"),
        "it compares with something else"
    );
}
