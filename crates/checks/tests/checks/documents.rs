//! Which documents the runner takes, and which it refuses before it asks for a page.

use crate::forms::{HOW_IT_WENT, NEW_MESSAGE};
use crate::site::{Site, document, outcomes, read, redirect, run, run_for};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use yours_core::formats::check::Check;
use yours_core::ids::FamilyId;
use yours_core::ports::versions::CheckError;
use yours_testkit::build::family;

/// The pages that the valid examples visit, with their wishes in them.
fn school() -> Site {
    let step = |number: u8, words: &str, ticked: &str| {
        format!(
            r#"<li>{words}
<form method="post" action="/steps">
<input type="hidden" name="_form_id" value="0123456789abcdef0123456789abcdef">
<input type="hidden" name="step" value="{number}">
<label><input type="checkbox" name="done"{ticked}> Done</label>
<button type="submit">Save step</button>
</form>
</li>"#
        )
    };
    let assignment = |ticked: &str| {
        let first = step(1, "Choose a plant near your window.", ticked);
        let second = step(2, "Draw its leaves and label the shapes.", "");
        format!("<section>\n<h2>Short steps</h2>\n<ol>\n{first}\n{second}\n</ol>\n</section>")
    };
    let home = r#"<h1>Hello, Mira Lumen.</h1>
<p><a class="button" href="/falling-behind">Falling behind</a></p>"#;
    let at_risk = r#"<section class="panel section">
<h2>Pupils at risk</h2>
<table>
<thead><tr><th>Pupil</th> <th>Missing</th></tr></thead>
<tbody><tr id="person-pupil-1"><th scope="row">Ana Mără</th> <td>2</td></tr></tbody>
</table>
</section>"#;
    let answered = HOW_IT_WENT
        .replace("\"right\"", "\"right\" checked")
        .replace("\"short\"", "\"short\" checked");
    Site::new()
        .page("/", home)
        .page("/falling-behind", at_risk)
        .page("/assignments?id=5", &assignment(""))
        .page("/assignments?id=5", &assignment(" checked"))
        .on("POST /steps", redirect(303, "/assignments?id=5"))
        .page("/assignments?id=4", HOW_IT_WENT)
        .page("/assignments?id=4", &answered)
        .on("POST /how-it-went", redirect(303, "/assignments?id=4"))
        .record(Ok(Some(json!({"done": true}))))
}

#[test]
fn contract_examples() {
    let contracts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts");
    let list = fs::read_to_string(contracts.join("examples.json")).unwrap();
    let list: Vec<Value> = serde_json::from_str(&list).unwrap();
    let (mut passed, mut refused) = (0, 0);
    for case in list.iter().filter(|case| case["format"] == "check") {
        let file = case["file"].as_str().unwrap();
        let text = fs::read_to_string(contracts.join(file)).unwrap();
        let Ok(check) = serde_json::from_str::<Check>(&text) else {
            assert!(case["error"].is_string(), "core refuses {file}");
            continue;
        };
        let site = Arc::new(school());
        match (run(&site, &check), case["reason"].as_str()) {
            (Ok(run), None) => {
                assert!(run.passed(), "{file}: {:?}", outcomes(&run));
                passed += 1;
            }
            (Err(CheckError::BadCheck { why }), Some(reason)) => {
                assert!(why.contains(reason), "{file}: {why}");
                assert!(site.asked().is_empty(), "{file}");
                refused += 1;
            }
            (other, _) => panic!("{file}: {other:?}"),
        }
    }
    assert!(passed > 0 && refused > 0);
}

/// A good first scene, and this step after the `open` of the second one.
fn with(step: Value) -> Value {
    document(json!([
        {"as": "pupil-1", "steps": [{"open": "/"}, {"expect_status": 200}]},
        {"as": "pupil-2", "steps": [{"open": "/"}, step]},
    ]))
}

fn with_record(name: &str, parameters: Value) -> Value {
    let record = json!({"record": name, "parameters": parameters, "equals": true});
    with(json!({"expect_record": record}))
}

/// Every place where a step names a link, a heading or a label.
fn with_a_name() -> Vec<Value> {
    let row = json!({"data_id": "assignment-5"});
    vec![
        json!({"follow": {"link": "Dne"}}),
        json!({"expect_text": {"target": {"link": "Dne"}, "contains": "x"}}),
        json!({"expect_text": {"target": {"heading": "Dne"}, "contains": "x"}}),
        json!({"expect_absent": {"target": {"label": "Dne"}, "text": "x"}}),
        json!({"expect_count": {"in": {"heading": "Dne"}, "exactly": 1}}),
        json!({"expect_order": {"in": {"heading": "Dne"}, "texts": ["x"]}}),
        json!({"expect_field": {"label": "Dne", "value": ""}}),
        json!({"submit": {"form": {"heading": "Dne"}, "fields": []}}),
        json!({"submit": {"form": {"label": "Dne"}, "fields": []}}),
        json!({"submit": {"form": row, "fields": [{"label": "Dne", "value": ""}]}}),
        json!({"submit": {"form": row, "fields": [], "button": "Dne"}}),
    ]
}

fn of_steps(count: usize) -> Value {
    let steps = vec![json!({"expect_status": 200}); count];
    let scenes = steps.chunks(50).map(|steps| {
        let mut steps = steps.to_vec();
        steps[0] = json!({"open": "/"});
        json!({"as": "pupil-1", "steps": steps})
    });
    document(scenes.collect())
}

/// Most of its characters have two bytes.
fn of_bytes(count: usize) -> Value {
    let absent = |text: String| json!({"expect_absent": {"target": {"page": true}, "text": text}});
    let fill = |rest: usize| {
        let mut steps = vec![absent("ă".repeat(4096)); 8];
        steps[0] = json!({"open": "/"});
        steps.extend([absent("y".repeat(4096)), absent("y".repeat(rest))]);
        document(json!([{"as": "pupil-1", "steps": steps}]))
    };
    let missing = count - fill(1).to_string().len();
    fill(1 + missing)
}

/// A bad document, how its refusal starts, and what it names.
fn bad_documents() -> Vec<(Value, &'static str, &'static str)> {
    let good = with(json!({"expect_status": 200}));
    let change = |place: &str, value: Value| {
        let mut document = good.clone();
        *document.pointer_mut(place).unwrap() = value;
        document
    };
    let kind = &good["names"]["records"][0];
    let done = json!({"label": "Done", "within": {"item": "Choose a plant"}, "value": "on"});
    let twice = json!({"form": {"heading": "Short steps"}, "fields": [done, done]});
    let no_expectation = json!([{"as": "pupil-1", "steps": [{"open": "/"}]}]);
    let second = "Scene 2, step 2:";
    vec![
        (change("/names/links", json!(["Dne", "Dne"])), "", "Dne"),
        (change("/names/headings", json!(["Dne", "Dne"])), "", "Dne"),
        (change("/names/labels", json!(["Dne", "Dne"])), "", "Dne"),
        (change("/names/records", json!([kind, kind])), "", "step"),
        (
            change("/scenes/1/as", json!("pupil-99")),
            "Scene 2",
            "pupil-99",
        ),
        (
            change("/scenes/1/steps/0", json!({"expect_status": 200})),
            "Scene 2, step 1:",
            "",
        ),
        (with_record("tick", json!({})), second, "tick"),
        (with_record("step", json!({"assignment": 5})), second, ""),
        (
            with_record("step", json!({"assignment": 5, "n": 1, "m": 2})),
            second,
            "",
        ),
        (with(json!({"submit": twice})), second, "Done"),
        (document(no_expectation), "", "expectation"),
        (of_steps(201), "", ""),
        (of_bytes(65_537), "", ""),
    ]
}

/// Why the runner refuses it. Nothing may be asked before.
fn refusal(wish: Option<&FamilyId>, document: Value) -> String {
    let site = Arc::new(school());
    let run = run_for(wish, &site, &read(document));
    let Err(CheckError::BadCheck { why }) = run else {
        panic!("not refused: {run:?}")
    };
    assert!(site.asked().is_empty(), "{why}");
    why
}

#[test]
fn bad_documents_send_nothing() {
    let wish = family("family-steps");
    for step in with_a_name() {
        // Declared, but only in the two lists where it does not belong.
        let mut document = with(step.clone());
        for list in ["links", "headings", "labels"] {
            let right = document["names"][list] == json!(["Dne"]);
            document["names"][list] = if right { json!([]) } else { json!(["Dne"]) };
        }
        let why = refusal(Some(&wish), document);
        assert!(why.starts_with("Scene 2, step 2:"), "{step}: {why}");
        assert!(why.contains("Dne"), "{step}: {why}");
    }
    for (document, start, name) in bad_documents() {
        let why = refusal(Some(&wish), document);
        assert!(!why.is_empty(), "no reason for {start}{name}");
        assert!(why.starts_with(start) && why.contains(name), "{why}");
    }
    // The records are the wish's, so a check of the owner has none.
    let record = with_record("step", json!({"assignment": 5, "n": 1}));
    let why = refusal(None, record);
    assert!(why.starts_with("Scene 2, step 2:"), "{why}");

    // The app's own names need no declaration.
    let form = json!({
        "form": {"heading": "New message"},
        "fields": [{"label": "Message", "value": "Hi"}],
        "button": "Send message",
    });
    let mut of_the_app = with(json!({"follow": {"link": "Messages"}}));
    let steps = of_the_app.pointer_mut("/scenes/1/steps").unwrap();
    steps.as_array_mut().unwrap().push(json!({"submit": form}));
    of_the_app["names"] = json!({"links": [], "headings": [], "labels": [], "records": []});
    for good in [of_the_app, of_steps(200), of_bytes(65_536)] {
        let site = Arc::new(school().page("/messages", NEW_MESSAGE));
        let run = run(&site, &read(good)).unwrap();
        assert!(run.passed(), "{:?}", outcomes(&run));
    }
}
