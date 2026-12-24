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

/// The class app's own form, where the teacher of `valid-typed-title.json` sets an assignment.
const NEW_ASSIGNMENT: &str = r#"<p class="eyebrow">FOR YOUR CLASS</p>
<h1>New assignment</h1>
<div class="panel form-panel">
<form method="post" action="/new-assignment">
<input type="hidden" name="_form_id" value="0123456789abcdef0123456789abcdef">
<label for="class">Class</label>
<select id="class" name="class"><option value="class-7a">7a</option></select>
<label for="title">Title</label> <input id="title" name="title">
<label for="instructions">Instructions</label>
<textarea id="instructions" name="instructions"></textarea>
<label for="deadline">Deadline</label>
<input type="datetime-local" id="deadline" name="deadline">
<button type="submit">Set assignment</button>
</form>
</div>"#;
const ASSIGNMENTS: &str = r#"<h1>Assignments</h1>
<ul class="cards assignment-list">
<li id="assignment-1"><h2><a href="/assignment?id=1">Observe the winter sky</a></h2></li>
<li id="assignment-9"><h2><a href="/assignment?id=9">Grow a bean in a jar</a></h2></li>
</ul>"#;
const BEAN: &str = r#"<h1>Grow a bean in a jar</h1>
<section>
<h2>Short steps</h2>
<ol><li>Put wet paper in a jar.</li> <li>Add one bean.</li></ol>
</section>"#;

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
        .page("/new-assignment", NEW_ASSIGNMENT)
        .on("POST /new-assignment", redirect(303, "/assignments"))
        .page("/assignments", ASSIGNMENTS)
        .page("/assignment?id=9", BEAN)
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
                assert!(run.passed(&check), "{file}: {:?}", outcomes(&run));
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
        let good = read(good);
        let run = run(&site, &good).unwrap();
        assert!(run.passed(&good), "{:?}", outcomes(&run));
    }
}

const TITLE: &str = "Grow a bean in a jar";

/// One that declares no name. The app has all but the title.
fn without_names(scenes: &[Value]) -> Value {
    let mut document = document(json!(scenes));
    document["names"] = json!({"links": [], "headings": [], "labels": [], "records": []});
    document
}

/// The steps of a teacher who sets an assignment with this title.
fn sets_it() -> [Value; 2] {
    let fields = json!([{"label": "Title", "value": TITLE}]);
    let submit = json!({"form": {"label": "Set assignment"}, "fields": fields});
    [
        json!({"open": "/new-assignment"}),
        json!({"submit": submit}),
    ]
}

fn looks_at(step: &Value) -> [Value; 3] {
    let open = json!({"open": "/assignments"});
    [open, step.clone(), json!({"expect_status": 200})]
}

/// A check can make something and open it by its title. That title is no name.
#[test]
fn a_link_can_have_a_text_that_an_earlier_step_typed() {
    let scene = |person: &str, steps: &[Value]| json!({"as": person, "steps": steps});
    let teacher = scene("teacher-1", &sets_it());
    for step in [
        json!({"follow": {"link": TITLE}}),
        json!({"follow": {"link": TITLE, "within": {"item": TITLE}}}),
        json!({"expect_text": {"target": {"link": TITLE}, "contains": "bean"}}),
        json!({"expect_absent": {"target": {"link": TITLE}, "text": "Toma"}}),
    ] {
        let pupil = scene("pupil-1", &looks_at(&step));
        let further_down = scene("teacher-1", &[&sets_it()[..], &looks_at(&step)].concat());
        for good in [vec![teacher.clone(), pupil.clone()], vec![further_down]] {
            let good = read(without_names(&good));
            let run = run(&Arc::new(school()), &good).unwrap();
            assert!(run.passed(&good), "{step}: {:?}", outcomes(&run));
        }
        let too_early = scene("teacher-1", &[&looks_at(&step)[..], &sets_it()].concat());
        for bad in [vec![pupil, teacher.clone()], vec![too_early]] {
            let why = refusal(None, without_names(&bad));
            assert!(why.starts_with("Scene 1, step 2:"), "{step}: {why}");
            assert!(!why.contains("bean"), "{why}");
        }
    }
}

/// The AI that writes the code may read why a check is refused. It is never told such a text.
#[test]
fn another_text_than_the_typed_one_is_refused_and_not_repeated() {
    let refused = |step: Value| {
        let teacher = json!({"as": "teacher-1", "steps": sets_it()});
        let pupil = json!({"as": "pupil-1", "steps": looks_at(&step)});
        let why = refusal(None, without_names(&[teacher, pupil]));
        assert!(why.starts_with("Scene 2, step 2:"), "{step}: {why}");
        why
    };
    for text in [
        "Grow a bean",
        "Grow a bean in a jar!",
        "grow a bean in a jar",
        "Grow a  bean in a jar",
    ] {
        let why = refused(json!({"follow": {"link": text}}));
        assert!(!why.contains("bean"), "{why}");
    }
    // Only a link. The AI has to know the other names.
    refused(json!({"expect_text": {"target": {"heading": TITLE}, "contains": "bean"}}));
    refused(json!({"expect_field": {"label": TITLE, "value": ""}}));
}
