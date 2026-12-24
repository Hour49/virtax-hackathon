//! What each question to the AI took and gave, for the report about an attempt.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use yours_adapter_llm::Client;
use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};

pub struct Notes {
    client: Client,
    folder: PathBuf,
}

impl Notes {
    pub fn new(client: Client, folder: PathBuf) -> Arc<Self> {
        std::fs::create_dir_all(&folder).unwrap();
        Arc::new(Self { client, folder })
    }

    pub fn say(&self, line: &str) {
        println!("{line}");
    }

    pub fn keep(&self, name: &str, text: &[u8]) {
        std::fs::write(self.folder.join(name), text).unwrap();
    }
}

impl Model for Notes {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async move {
            let started = Instant::now();
            let reply = self.client.ask(question).await;
            let Question {
                prompt,
                prompt_version,
                try_number,
                ..
            } = question;
            let name = format!("{prompt}-{prompt_version}, try {try_number}");
            let seconds = started.elapsed().as_secs();
            match &reply {
                Ok(Reply { text, usage }) => {
                    self.keep(&format!("{prompt}-try-{try_number}.txt"), text.as_bytes());
                    self.say(&format!(
                        "{name}: an answer after {seconds} s, {} tokens in, {} out, {} micro-dollars",
                        usage.input_tokens, usage.output_tokens, usage.cost_micro_dollars
                    ));
                }
                // The reason can hold words of the service, and with them the address of the account.
                Err(ModelError::Unavailable { why }) if !why.contains('@') => {
                    self.say(&format!(
                        "{name}: nobody can ask now, after {seconds} s: {why}"
                    ));
                }
                Err(error) => {
                    let kind = format!("{error:?}");
                    let kind = kind.split([' ', '{']).next().unwrap_or_default();
                    self.say(&format!("{name}: {kind} after {seconds} s"));
                }
            }
            reply
        })
    }
}
