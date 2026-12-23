//! The suite for `Model`. The real client runs it against a small server that plays the service, so
//! it costs nothing.

use super::cases;
use std::sync::Arc;
use yours_core::ports::model::{Model, ModelError, Question};

/// What the real client tests by itself, against that server or on its own store.
pub const NOT_PROVEN: [&str; 5] = [
    "a call ends at its time limit",
    "it tries again only when the service is busy, and not for ever",
    "kept answers and the money spent survive a restart",
    "two equal questions at the same moment are paid once",
    "many questions at the same moment do not go over the cap together",
];

pub struct Setup {
    /// It has not been asked anything yet.
    pub model: Arc<dyn Model>,
    /// It has an answer, and so has the same question with other fields, also on the second try.
    pub question: Question,
    pub answer: String,
    /// Its answer is longer than it allows.
    pub too_long: Question,
    /// A model that may not spend anything more.
    pub without_money: Arc<dyn Model>,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        the_same_question_is_paid_once
        every_field_makes_another_question
        an_answer_that_was_cut_off_is_an_error
        without_money_nothing_is_asked
    }
}

async fn the_same_question_is_paid_once(setup: Setup) {
    let first = setup.model.ask(&setup.question).await.unwrap();
    assert_eq!(first.text, setup.answer);
    assert!(first.usage.cost_micro_dollars > 0);
    assert!(first.usage.input_tokens > 0 && first.usage.output_tokens > 0);
    let again = setup.model.ask(&setup.question).await.unwrap();
    assert_eq!(again.text, setup.answer);
    assert_eq!(again.usage.cost_micro_dollars, 0);
}

/// Above all the number of the try: with the kept answer, the second try would get the same broken
/// code as the first.
async fn every_field_makes_another_question(setup: Setup) {
    let first = &setup.question;
    setup.model.ask(first).await.unwrap();
    let changes: [fn(&mut Question); 6] = [
        |question| question.try_number += 1,
        |question| question.model.push('x'),
        |question| question.prompt_version += 1,
        |question| question.instructions.push('x'),
        |question| question.input.push('x'),
        |question| question.max_answer_tokens += 1,
    ];
    for (number, change) in changes.into_iter().enumerate() {
        let mut other = first.clone();
        change(&mut other);
        let answer = setup.model.ask(&other).await.unwrap();
        assert!(answer.usage.cost_micro_dollars > 0, "change {number}");
    }
}

/// The second time too: it was not kept as if it were whole.
async fn an_answer_that_was_cut_off_is_an_error(setup: Setup) {
    for _ in 0..2 {
        let answer = setup.model.ask(&setup.too_long).await;
        assert_eq!(answer, Err(ModelError::CutOff));
    }
}

async fn without_money_nothing_is_asked(setup: Setup) {
    let answer = setup.without_money.ask(&setup.question).await;
    assert_eq!(answer, Err(ModelError::CapReached));
}
