//! The fake AI.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use yours_core::ports::model::{Model, ModelError, Question};
use yours_testkit::model::{FakeModel, Recording};
use yours_testkit::{run, suite};

fn question(input: &str) -> Question {
    Question {
        model: "a-model".to_owned(),
        prompt: "write-code".to_owned(),
        prompt_version: 1,
        instructions: "Answer in the format.".to_owned(),
        input: input.to_owned(),
        try_number: 1,
        max_answer_tokens: 100,
    }
}

#[test]
fn the_fake_passes_the_suite() {
    run(suite::model::run(async || {
        let recordings = vec![
            Recording::new("write-code", "the code"),
            Recording::new("write-code", "other code").on_try(2),
            Recording::new("write-codex", "the code of another prompt"),
        ];
        let short = Question {
            max_answer_tokens: 1,
            ..question("steps")
        };
        suite::model::Setup {
            model: Arc::new(FakeModel::new(recordings.clone())),
            question: question("steps"),
            answer: "the code".to_owned(),
            too_long: short,
            without_money: Arc::new(FakeModel::with_cap(recordings, 0)),
        }
    }));
}

#[test]
fn the_recording_is_chosen_by_prompt_try_and_input() {
    let list = r#"[
        { "prompt": "write-code", "input_has": "plant", "reply": "about plants" },
        { "prompt": "write-code", "reply": "about anything" },
        { "prompt": "write-code", "try_number": 2, "reply": "better" }
    ]"#;
    let model = FakeModel::new(serde_json::from_str(list).unwrap());
    let text = |question: Question| run(model.ask(&question)).map(|reply| reply.text);
    assert_eq!(text(question("a plant")).unwrap(), "about plants");
    assert_eq!(text(question("a stone")).unwrap(), "about anything");
    let second = Question {
        try_number: 2,
        ..question("a plant")
    };
    assert_eq!(text(second).unwrap(), "better");

    let unknown = Question {
        prompt: "write-check".to_owned(),
        ..question("a plant")
    };
    let Err(ModelError::Refused { why }) = text(unknown) else {
        unreachable!("there is no recording")
    };
    assert!(why.contains("write-check"));
    assert_eq!(model.asked().len(), 4);
}

#[test]
fn a_failure_is_not_kept_and_the_cap_leaves_kept_answers() {
    run(async {
        let recordings = vec![Recording::new("write-code", "the code")];
        let model = FakeModel::with_cap(recordings, 1);
        model.faults.next((), ModelError::Busy);
        assert_eq!(model.ask(&question("a")).await, Err(ModelError::Busy));
        assert_eq!(model.spent_micro_dollars(), 0);
        model.ask(&question("a")).await.unwrap();
        let other = model.ask(&question("b")).await;
        assert_eq!(other, Err(ModelError::CapReached));
        model.ask(&question("a")).await.unwrap();
    });
}

#[test]
fn a_reply_that_was_cut_off_costs_money() {
    let model = FakeModel::new(vec![Recording::new("write-code", "a long reply")]);
    let short = Question {
        max_answer_tokens: 1,
        ..question("a")
    };
    assert_eq!(run(model.ask(&short)), Err(ModelError::CutOff));
    assert!(model.spent_micro_dollars() > 0);
}
