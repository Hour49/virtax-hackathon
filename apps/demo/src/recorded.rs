//! The three wishes that the demo can play, and what stands in for the AI. The rules are in the spec, "Step 2".

use yours_core::Answer;
use yours_core::access::Role;
use yours_core::ports::model::{Model, ModelError, Question, Reply};

/// The recorded answers save under this family. The data service refuses it for every wish but the recorded one.
pub const FAMILY: &str = "7c1e4b90d2a64f3c8e5b17a9f0c3d682";

/// So many wishes are made in one run. (guess)
pub const MOST_WISHES: usize = 6;

/// Why a wish comes back before anybody works on it.
pub const OTHER_WORDS: &str = "This demo can't play this wish. Nobody works on it.";
pub const NOT_THE_NORMAL_APP: &str =
    "This demo plays a wish only for somebody who uses the normal app.";
pub const NO_ROOM: &str =
    "This run has made six wishes, and that is all it has room for. Start the demo again.";

/// One wish with the answers that an AI gave to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// Whoever else sends these words gets them back.
    pub role: Role,
    pub words: String,
    /// The answer about the test.
    pub check: String,
    /// The answer about the code. `FAMILY` stands in it wherever it saves something.
    pub code: String,
}

/// The real ones, from 24 December 2026: for a teacher, a pupil and a parent. Not built yet.
pub fn recorded() -> Vec<Recorded> {
    vec![]
}

/// Stands at the form for a wish, in place of the sentence about an AI service on the internet. Not built yet.
pub fn note(_wishes: &[Recorded]) -> String {
    String::new()
}

/// Answers as the AI did: to the words and the role of a recorded wish, once. To everything else there is no
/// answer, so a wish that fails its test ends and doesn't wait for ever.
#[derive(Debug, Clone)]
pub struct Player {
    pub wishes: Vec<Recorded>,
}

impl Model for Player {
    fn ask<'a>(&'a self, _: &'a Question) -> Answer<'a, Reply, ModelError> {
        let why = "not built yet".to_owned();
        Box::pin(async { Err(ModelError::Refused { why }) })
    }
}
