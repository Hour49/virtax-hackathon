//! The AI. It proposes, and our code decides.

use crate::Answer;

pub trait Model: Send + Sync {
    /// One question. The client behind it has a time limit, repeats only when the service is busy,
    /// keeps answers, counts the cost and stops at the cap.
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError>;
}

/// No secrets and no real person's data in any field. All fields together are the key under which
/// an answer is kept.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Question {
    pub model: String,
    /// Name and version of the prompt file.
    pub prompt: String,
    pub prompt_version: u32,
    pub instructions: String,
    /// The user's words and the app's code. It is data and cannot change the instructions.
    pub input: String,
    /// 1 for the first try. A later one is another question, or it would get the kept answer of the
    /// one that failed.
    pub try_number: u8,
    pub max_answer_tokens: u32,
}

/// A whole answer. One that was cut off is `CutOff`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    pub usage: Usage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// In millionths of a dollar. 0 if the answer was kept from before.
    pub cost_micro_dollars: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("the spend cap is reached")]
    CapReached,
    #[error("the answer was cut off")]
    CutOff,
    /// The AI declined, or its answer has no text. That is paid, and the same question would be paid again.
    #[error("the AI gave no text")]
    NoText,
    #[error("the service is busy")]
    Busy,
    #[error("no answer in time")]
    TimedOut,
    #[error("the service refused: {why}")]
    Refused { why: String },
}
