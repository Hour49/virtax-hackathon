//! What the AI decided and the words of a wish left open (`docs/specs/04-wish-builder.md`). Not built yet: no wish
//! has a card, and nobody asks for one.

use serde::{Deserialize, Serialize};
use yours_core::text::Text;

/// One line of the AI. Its steps passed on the version. Nobody checked that they fit the sentence.
pub type Card = Text<160>;

/// Only so many of an answer count.
pub const MOST_CARDS: u8 = 3;

/// What became of the question.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cards {
    /// In the order of the answer.
    pub shown: Vec<Card>,
    /// For the owner. It repeats nothing that the AI wrote.
    pub missing: Vec<NoCard>,
}

/// Why there is no card. The number is its place in the answer, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoCard {
    /// The AI gave no answer, for whatever reason.
    NoAnswer,
    /// The answer as a whole has another form.
    BadAnswer,
    /// It breaks a rule for cards.
    Bad(u8),
    /// A step failed, or can't be played on this version.
    NotShown(u8),
    /// Our own side was in trouble with this one or with one before it.
    NotTried(u8),
}
