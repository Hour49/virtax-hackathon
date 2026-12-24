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

/// Why there is no answer.
///
/// **What may have been paid uses up a try, and what cost nothing waits.** `CutOff`, `NoText`, `TimedOut` and
/// `Lost` count as paid, and the same question would be paid again. `CapReached`, `Busy`, `Unavailable` and
/// `Refused` cost nothing, so the same question can come again later.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("the spend cap is reached")]
    CapReached,
    #[error("the answer was cut off")]
    CutOff,
    /// The AI declined, or its answer has no text.
    #[error("the AI gave no text")]
    NoText,
    #[error("the service is busy")]
    Busy,
    #[error("no answer in time")]
    TimedOut,
    /// The question went out, and nothing came back that we can use: the connection broke, the service failed,
    /// or its reply can't be read. `why` is for the owner. It can have words of the service in it, so it never
    /// goes into a question.
    #[error("the answer got lost: {why}")]
    Lost { why: String },
    /// Nobody can ask the AI now, whatever the question is: the limit of the account is reached, nobody is signed
    /// in, or the program for it is missing. It can last for hours and a person may have to help, so `why` is for
    /// the owner. Nothing in a question or in an answer leads to it, so it says nothing about a wish.
    #[error("the AI can't be asked now: {why}")]
    Unavailable { why: String },
    /// The service did not take this one question, or it never went out.
    #[error("the service refused: {why}")]
    Refused { why: String },
}
