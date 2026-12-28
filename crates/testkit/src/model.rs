//! The AI with replies that were written down before. It is paid, forgetful and limited, as the real
//! one is: a question costs money, the same question again does not, and a long reply is cut off.

use crate::fault::Faults;
use crate::lock;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;
use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply, Usage};

fn first_try() -> u8 {
    1
}

/// One reply, and the questions that it answers. A test can also keep a list of them as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recording {
    /// The name of the prompt.
    pub prompt: String,
    /// The input must contain this text. Empty fits every input.
    #[serde(default)]
    pub input_has: String,
    #[serde(default = "first_try")]
    pub try_number: u8,
    pub reply: String,
}

impl Recording {
    /// For the first try, whatever the input is.
    pub fn new(prompt: &str, reply: &str) -> Self {
        Self {
            prompt: prompt.to_owned(),
            input_has: String::new(),
            try_number: 1,
            reply: reply.to_owned(),
        }
    }

    /// The wish may be done (spec 11). Without this answer, no wish gets as far as its test.
    pub fn okay() -> Self {
        Self::new("wish-okay", r#"{"answer":"okay"}"#)
    }

    pub fn about(mut self, input_has: &str) -> Self {
        input_has.clone_into(&mut self.input_has);
        self
    }

    pub fn on_try(mut self, number: u8) -> Self {
        self.try_number = number;
        self
    }

    fn fits(&self, question: &Question) -> bool {
        self.prompt == question.prompt
            && self.try_number == question.try_number
            && question.input.contains(&self.input_has)
    }
}

#[derive(Default)]
struct State {
    asked: Vec<Question>,
    kept: HashMap<Question, Reply>,
    spent: u64,
}

/// The fake of `Model`. The first recording that fits is the reply. A question without one is an
/// error that names its prompt.
pub struct FakeModel {
    recordings: Vec<Recording>,
    cap_micro_dollars: u64,
    state: Mutex<State>,
    /// The next question fails like this.
    pub faults: Faults<(), ModelError>,
}

/// About four characters are one token.
fn tokens(text: &str) -> u64 {
    text.chars().count().div_ceil(4) as u64
}

impl FakeModel {
    pub fn new(recordings: Vec<Recording>) -> Self {
        Self::with_cap(recordings, u64::MAX)
    }

    /// Once so much is spent, only answers that were kept come back.
    pub fn with_cap(recordings: Vec<Recording>, cap_micro_dollars: u64) -> Self {
        Self {
            recordings,
            cap_micro_dollars,
            state: Mutex::default(),
            faults: Faults::default(),
        }
    }

    /// Every question so far, also those that failed. A test can look that no expectation and no
    /// personal data is in them.
    pub fn asked(&self) -> Vec<Question> {
        lock(&self.state).asked.clone()
    }

    pub fn spent_micro_dollars(&self) -> u64 {
        lock(&self.state).spent
    }

    fn answer(&self, question: &Question) -> Result<Reply, ModelError> {
        let mut state = lock(&self.state);
        state.asked.push(question.clone());
        if let Some(mut kept) = state.kept.get(question).cloned() {
            kept.usage.cost_micro_dollars = 0;
            return Ok(kept);
        }
        if let Some(error) = self.faults.take(&()) {
            return Err(error);
        }
        if state.spent >= self.cap_micro_dollars {
            return Err(ModelError::CapReached);
        }
        let mut recordings = self.recordings.iter();
        let found = recordings.find(|recording| recording.fits(question));
        let recording = found.ok_or_else(|| ModelError::Refused {
            why: format!(
                "no recorded reply for the prompt `{}`, try {}",
                question.prompt, question.try_number
            ),
        })?;
        let input = tokens(&question.instructions) + tokens(&question.input);
        let output = tokens(&recording.reply);
        let is_cut_off = output > u64::from(question.max_answer_tokens);
        let output = output.min(question.max_answer_tokens.into());
        let cost = 1 + input + 5 * output;
        state.spent = state.spent.saturating_add(cost);
        // We pay for it, but it is no answer, and it is not kept.
        if is_cut_off {
            return Err(ModelError::CutOff);
        }
        let reply = Reply {
            text: recording.reply.clone(),
            usage: Usage {
                input_tokens: input,
                output_tokens: output,
                cost_micro_dollars: cost,
            },
        };
        state.kept.insert(question.clone(), reply.clone());
        Ok(reply)
    }
}

impl Model for FakeModel {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async move { self.answer(question) })
    }
}
