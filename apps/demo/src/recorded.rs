//! The three wishes that the demo can play, and what stands in for the AI. The rules are in the spec, "Step 2".

use std::future::ready;
use std::iter::once;
use yours_core::Answer;
use yours_core::access::Role;
use yours_core::ports::model::{Model, ModelError, Question, Reply, Usage};

/// The recorded answers save under this family. The data service refuses it for every wish but the recorded one.
pub const FAMILY: &str = "7c1e4b90d2a64f3c8e5b17a9f0c3d682";

/// So many wishes are made in one run. (guess)
pub const MOST_WISHES: usize = 6;

/// Why a wish comes back before anybody works on it.
pub const OTHER_WORDS: &str = "This demo can't play this wish. Nobody works on it.";
/// The right words, but for a place that they have shown us in the app.
pub const WITH_A_PLACE: &str =
    "This demo can play this wish only as it is. Send it without a place.";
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

/// An answer that the AI gave, to the letter.
macro_rules! real {
    ($file:literal) => {
        include_str!(concat!(
            "../../../crates/wishes/src/build/tests/recorded/",
            $file
        ))
    };
}

/// What the AI said of each of the three when it was asked if they are okay (spec 11), on 28 December 2026.
const OKAY: &str = real!("wishes-1-to-3-okay.txt");

/// The real ones, from 24 December 2026, in the order in which the form names them.
pub fn recorded() -> Vec<Recorded> {
    let wish = |role, words: &str, check: &str, code: &str| Recorded {
        role,
        words: words.to_owned(),
        check: check.to_owned(),
        code: code.to_owned(),
    };
    vec![
        wish(
            Role::Pupil,
            "Split long tasks into short steps and let me tick them off.",
            real!("wish-2-check.txt"),
            real!("wish-2-code.txt"),
        ),
        wish(
            Role::Teacher,
            "Show me who has missed two deadlines in a row.",
            real!("wish-1-check.txt"),
            real!("wish-1-code.txt"),
        ),
        wish(
            Role::Parent,
            "Show me one page with everything for this week.",
            real!("wish-3-check.txt"),
            real!("wish-3-code.txt"),
        ),
    ]
}

/// As the builder writes it into its questions.
fn name_of(role: Role) -> &'static str {
    match role {
        Role::Pupil => "pupil",
        Role::Teacher => "teacher",
        Role::Parent => "parent",
        // The demo has the class app only.
        Role::Of(words) => words.as_str(),
    }
}

/// For the wishes whose maker can open the app and find nothing new. A test compares this with the school.
fn where_to_look(role: Role) -> Option<&'static str> {
    match role {
        Role::Pupil => Some(
            "It shows in \"Keep a field notebook\" (class 7a) and in \"Plan next week's walk\" (class 7b). Short tasks stay as they are.",
        ),
        Role::Teacher => {
            Some("In Toma's class nobody has missed two in a row, so that list is empty.")
        }
        Role::Parent | Role::Of(_) => None,
    }
}

/// Stands at the form for a wish, in place of the sentence about an AI service on the internet. Each line becomes a
/// paragraph: in one block of text nobody finds theirs.
pub fn note(wishes: &[Recorded]) -> String {
    let first = [
        "There is no AI in this demo. It plays the answers that an AI gave on 24 and 28 December 2026 to three wishes, word for word, for somebody who uses the normal app.",
        // `control` says above this form that a new wish is added to the app that they use now.
        "If you use a version, change to the normal app first.",
    ];
    let last = "Any other wish comes back to you, and nobody works on it.";
    let theirs = wishes.iter().flat_map(|wish| {
        let can_send = format!("A {} can send: {}", name_of(wish.role), wish.words);
        once(can_send).chain(where_to_look(wish.role).map(str::to_owned))
    });
    let lines = first.map(str::to_owned).into_iter().chain(theirs);
    lines
        .chain([last.to_owned()])
        .collect::<Vec<_>>()
        .join("\n")
}

/// Answers as the AI did: to the words and the role of a recorded wish, once. To everything else there is no
/// answer, so a wish that fails its test ends and doesn't wait for ever.
#[derive(Debug, Clone)]
pub struct Player {
    pub wishes: Vec<Recorded>,
}

impl Model for Player {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        // `Refused` or `Busy` would let the wish wait for ever.
        let text = self.answer(question).ok_or(ModelError::NoText);
        let usage = Usage {
            input_tokens: 0,
            output_tokens: 0,
            cost_micro_dollars: 0,
        };
        Box::pin(ready(text.map(|text| Reply { text, usage })))
    }
}

impl Player {
    fn answer(&self, question: &Question) -> Option<String> {
        // A later try is about what was wrong with the answer, and nobody has recorded that.
        if question.try_number != 1 {
            return None;
        }
        let part = |name| part(&question.input, name);
        let (who, words) = (part("WHO ASKS")?, part("THE WISH")?);
        let mut wishes = self.wishes.iter();
        let wish = wishes.find(|wish| name_of(wish.role) == who && wish.words == words)?;
        match question.prompt.as_str() {
            "wish-okay" => Some(OKAY.to_owned()),
            "wish-check" => Some(wish.check.clone()),
            "wish-code" => Some(wish.code.replace(FAMILY, part("FAMILY ID")?)),
            _ => None,
        }
    }
}

/// What stands in this part of a question, without spaces and line ends around it. Each part begins with a line
/// `=== MARK NAME ===`. The mark is the same in all of them and comes from the whole question, so no text in it can
/// begin a part of its own (`crates/wishes/src/build/question.rs`).
fn part<'a>(input: &'a str, name: &str) -> Option<&'a str> {
    let (mark, _) = input.strip_prefix("=== ")?.split_once(' ')?;
    let (_, rest) = input.split_once(&format!("=== {mark} {name} ===\n"))?;
    let border = format!("=== {mark} ");
    rest.split(border.as_str()).next().map(str::trim)
}
