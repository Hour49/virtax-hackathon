//! The program `past-us`: the comparison of an update, on two recorded steps and with somebody's changes (spec 09,
//! "The page 'Try to get a mistake past us'"). A command goes in, one JSON line comes out.

use super::kept;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use yours_core::formats::release::OperationKind;
use yours_core::ids::Hash;
use yours_core::ports::versions::DataOperation;
use yours_updates::compare::{CompareInput, Reason, RecordedStep, Run, StepKey, Verdict, compare};

/// Of `CHANGES`. Linux takes no word longer than 131,071 bytes, and the same command has to run here and in the browser.
const MOST_BYTES: usize = 120_000;
const MOST_OPERATIONS: usize = 100;

/// Why there is no answer, in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

fn refused(why: impl Into<String>) -> Refused {
    Refused(why.into())
}

/// Carries out one command, such as `["compare", "harmless"]`, on this recording, the text of `recorded.json`.
pub fn answer(words: &[&str], recorded: &str) -> Result<String, Refused> {
    let unread = |why: String| Refused(format!("the recording can't be read: {why}"));
    let is_known = matches!(words, ["shown"] | ["compare"] | ["compare", _]);
    if !is_known {
        return Err(refused("there is no such command"));
    }
    let mut input = kept::read(recorded).map_err(unread)?;
    let steps = kept::on_the_page(&input).ok_or_else(|| unread("a step is not there".into()))?;
    let said = match words {
        ["shown"] => shown(&input, &steps)?,
        ["compare", "harmless"] => {
            input.b_plus = kept::read_harmless(recorded).map_err(unread)?;
            verdicts(&input, &steps)
        }
        ["compare", changes] => {
            change(&mut input.b_plus, &steps, changes)?;
            verdicts(&input, &steps)
        }
        _ => verdicts(&input, &steps),
    };
    Ok(said.to_string())
}

fn shown(input: &CompareInput, steps: &[StepKey; 2]) -> Result<Value, Refused> {
    let worlds = [
        ("old", &input.a),
        ("old_again", &input.a2),
        ("old_with_wish", &input.a_plus),
        ("new", &input.b),
        ("new_with_wish", &input.b_plus),
    ];
    let steps = steps.iter().zip(1..).map(|(key, number)| {
        let html = worlds.map(|(name, run)| html(run, key).map(|html| (name, html)));
        let html = html
            .into_iter()
            .collect::<Result<BTreeMap<_, _>, Refused>>()?;
        let version = step(&input.b_plus, key)?;
        let operations = version.operations.iter().zip(1..);
        let operations: Vec<_> = operations
            .map(|(one, number)| operation(one, number))
            .collect();
        Ok(json!({
            "number": number,
            "journey": key.journey,
            "step": key.step,
            "person": key.person,
            "address": version.address,
            "html": html,
            "operations": operations,
        }))
    });
    let steps = steps.collect::<Result<Vec<_>, Refused>>()?;
    Ok(json!({ "people": input.people, "steps": steps }))
}

fn step<'a>(run: &'a Run, key: &StepKey) -> Result<&'a RecordedStep, Refused> {
    let step = run.steps.get(key);
    step.ok_or_else(|| refused("a step of the recording is not there"))
}

fn html<'a>(run: &'a Run, key: &StepKey) -> Result<&'a str, Refused> {
    let page = step(run, key)?.page.as_ref();
    let page = page.map_err(|_| refused("a page of the recording is not there"))?;
    std::str::from_utf8(&page.body).map_err(|_| refused("a page of the recording is no text"))
}

/// The recording has only the hash of each value, so nobody can read one here.
fn operation(one: &DataOperation, number: usize) -> Value {
    let kind = match one.kind {
        OperationKind::Read => "read",
        OperationKind::Write => "write",
    };
    let fields: Vec<_> = one.content.keys().collect();
    json!({ "number": number, "kind": kind, "operation": one.operation, "fields": fields })
}

/// What somebody changed in one step of the new app with the wish. Whatever is missing is as recorded.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    step: usize,
    html: Option<String>,
    /// The whole new list.
    operations: Option<Vec<Done>>,
}

/// A recorded operation, by its number in `shown`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Done {
    recorded: usize,
    #[serde(default)]
    set: BTreeMap<String, String>,
}

fn change(version: &mut Run, steps: &[StepKey; 2], changes: &str) -> Result<(), Refused> {
    if changes.len() > MOST_BYTES {
        let long = changes.len();
        return Err(Refused(format!(
            "the change has {long} bytes, and {MOST_BYTES} is the most"
        )));
    }
    let changes: Vec<Change> = serde_json::from_str(changes)
        .map_err(|why| Refused(format!("this is no list of changes: {why}")))?;
    let mut changed = BTreeSet::new();
    for Change {
        step: number,
        html,
        operations,
    } in changes
    {
        let key = number.checked_sub(1).and_then(|at| steps.get(at));
        let step = key.and_then(|key| version.steps.get_mut(key));
        let step = step.ok_or_else(|| Refused(format!("there is no step {number}")))?;
        if !changed.insert(number) {
            return Err(Refused(format!("step {number} is there twice")));
        }
        if html.is_none() && operations.is_none() {
            return Err(Refused(format!("nothing is changed in step {number}")));
        }
        if let Some(html) = html {
            let page = step.page.as_mut();
            let page = page.map_err(|_| refused("a page of the recording is not there"))?;
            page.body = html.into_bytes();
        }
        if let Some(operations) = operations {
            step.operations = done(&step.operations, operations)?;
        }
    }
    Ok(())
}

fn done(recorded: &[DataOperation], list: Vec<Done>) -> Result<Vec<DataOperation>, Refused> {
    if list.len() > MOST_OPERATIONS {
        let many = list.len();
        return Err(Refused(format!(
            "a step has {many} saves and reads, and {MOST_OPERATIONS} is the most"
        )));
    }
    let list = list.into_iter().map(|one| {
        let number = one.recorded;
        let same = number.checked_sub(1).and_then(|at| recorded.get(at));
        let same = same.ok_or_else(|| Refused(format!("there is no save or read {number}")))?;
        let mut operation = same.clone();
        for (name, text) in one.set {
            let mut fields = operation.content.iter_mut();
            let field = fields.find(|(field, _)| field.as_str() == name);
            let (_, hash) =
                field.ok_or_else(|| Refused(format!("number {number} has no field {name:?}")))?;
            // As `yours_access` makes it for each field of a request.
            *hash = Hash::of(Value::from(text).to_string().as_bytes());
        }
        Ok(operation)
    });
    list.collect()
}

fn verdicts(input: &CompareInput, steps: &[StepKey; 2]) -> Value {
    let found = compare(input);
    let (mut overall, about) = verdict(&found.overall);
    let about = about.and_then(|about| steps.iter().position(|key| key == about));
    overall["step"] = json!(about.map(|at| at + 1));
    let steps = steps.each_ref().map(|key| found.steps.get(key));
    let steps = steps.map(|found| found.map(|found| verdict(found).0));
    json!({ "overall": overall, "steps": steps })
}

/// In the words of `evidence/faults/results`, and the step that it is about.
fn verdict(verdict: &Verdict) -> (Value, Option<&StepKey>) {
    fn why<'a, Kind: Debug>(says: &str, reason: &'a Reason<Kind>) -> (Value, Option<&'a StepKey>) {
        let Reason { kind, step, place } = reason;
        let said = json!({ "says": says, "why": format!("{kind:?}"), "place": place });
        (said, step.as_ref())
    }
    match verdict {
        Verdict::Same => (json!({ "says": "same" }), None),
        Verdict::NeedsPerson(reason) => why("asks", reason),
        Verdict::Unsure(reason) => why("unsure", reason),
        Verdict::Failed(reason) => why("failed", reason),
    }
}
