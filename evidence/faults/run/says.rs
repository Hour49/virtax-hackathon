//! What the detectors say, as JSON.

use serde_json::{Value, json};
use std::fmt::Debug;
use yours_core::formats::check::Check;
use yours_core::ports::versions::{CheckError, CheckRun, StepRun};
use yours_updates::compare::{CompareInput, Comparison, Reason, Verdict};

/// A check that doesn't pass names the first step that failed.
pub fn check(check: &Check, ran: &Result<CheckRun, CheckError>) -> Value {
    match ran {
        Ok(run) if run.passed(check) => json!({ "passes": true, "steps": run.steps.len() }),
        Ok(run) => {
            let failed = run.steps.iter().find_map(|step| match step {
                StepRun::Failed(failure) => Some(failure),
                StepRun::Passed | StepRun::NotReached => None,
            });
            json!({ "passes": false, "failed": failed.map(|failure| json!({
                "scene": failure.scene,
                "step": failure.step,
                "reason": failure.reason,
            })) })
        }
        Err(CheckError::NotTyped { .. }) => {
            json!({ "passes": false, "failed": "a link is missing" })
        }
        // Then nobody knows anything, and a number made of it would be wrong.
        Err(error) => panic!("the check did not run: {error}"),
    }
}

/// Every step that isn't the same, and what the comparison says about the whole version.
pub fn comparison(input: &CompareInput, found: &Comparison) -> Value {
    let steps = found.steps.iter();
    let other = steps.filter(|(_, verdict)| **verdict != Verdict::Same);
    let other = other.map(|(key, one)| {
        json!({
            "step": format!("{} {} {}", key.journey, key.step, key.person),
            "address": input.b_plus.steps.get(key).map(|step| step.address.clone()),
            "verdict": verdict(one),
        })
    });
    json!({
        "steps": found.steps.len(),
        "possible": input.b_plus.steps.values().filter(|step| step.possible).count(),
        "overall": verdict(&found.overall),
        "not_the_same": other.collect::<Vec<_>>(),
        "not_opened": found.unreached,
    })
}

pub fn verdict(verdict: &Verdict) -> Value {
    fn why<Kind: Debug>(says: &str, reason: &Reason<Kind>) -> Value {
        json!({ "says": says, "why": format!("{:?}", reason.kind), "place": reason.place })
    }
    match verdict {
        Verdict::Same => json!({ "says": "same" }),
        Verdict::NeedsPerson(reason) => why("asks", reason),
        Verdict::Unsure(reason) => why("unsure", reason),
        Verdict::Failed(reason) => why("failed", reason),
    }
}
