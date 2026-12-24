//! Stands in front of the AI. A question can wait here for its turn, for as long as a test wants.

use std::sync::Arc;
use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_testkit::model::FakeModel;
use yours_testkit::orders::Turns;

pub struct Porter {
    model: Arc<FakeModel>,
    /// Whoever waits has the words of their wish as a name.
    pub turns: Turns,
}

impl Porter {
    pub fn new(model: Arc<FakeModel>) -> Self {
        Self {
            model,
            turns: Turns::default(),
        }
    }
}

/// The words of the wish that a question is about.
fn wish_of(question: &Question) -> String {
    let (_, rest) = question.input.split_once(" THE WISH ===\n").unwrap();
    let words = rest.split_once("\n=== ").map_or(rest, |(words, _)| words);
    words.trim_end().to_owned()
}

impl Model for Porter {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async move {
            self.turns.turn(wish_of(question)).await;
            self.model.ask(question).await
        })
    }
}
