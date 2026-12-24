//! Where no AI is set up, the builder and the trials still exist: yes, no and going back need no AI.

use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_core::ports::versions::{Rebuild, RebuildError, RebuildOrder, Rebuilt};

/// It refuses every question. That costs nothing, so a wish that was taken before waits and is kept.
pub struct NoAi;

fn why() -> String {
    "no AI is set up".to_owned()
}

impl Model for NoAi {
    fn ask<'a>(&'a self, _: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async { Err(ModelError::Refused { why: why() }) })
    }
}

/// An update can't wait for an AI that nobody sets up. The try is used up, and in the end the wish counts as "not
/// carried over", if git could not do it alone.
impl Rebuild for NoAi {
    fn rebuild<'a>(&'a self, _: &'a RebuildOrder) -> Answer<'a, Rebuilt, RebuildError> {
        Box::pin(async { Err(RebuildError::NotUsable { why: why() }) })
    }
}
