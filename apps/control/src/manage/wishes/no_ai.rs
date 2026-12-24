//! Where no AI is set up, the builder and the trials still exist: yes, no and going back need no AI.

use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};

/// It refuses every question. That costs nothing, so a wish that was taken before waits and is kept.
pub struct NoAi;

impl Model for NoAi {
    fn ask<'a>(&'a self, _: &'a Question) -> Answer<'a, Reply, ModelError> {
        let why = "no AI is set up".to_owned();
        Box::pin(async { Err(ModelError::Refused { why }) })
    }
}
