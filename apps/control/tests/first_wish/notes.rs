//! What each question to the AI took and gave, for the report about an attempt.

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use yours_adapter_llm::Client;
use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};

pub struct Notes {
    client: Client,
    folder: PathBuf,
    asked: Mutex<Vec<Value>>,
}

impl Notes {
    pub fn new(client: Client, folder: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            client,
            folder,
            asked: Mutex::default(),
        })
    }

    pub fn keep(&self, name: &str, text: &[u8]) {
        let path = self.folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Every question so far, in its order.
    pub fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }
}

impl Model for Notes {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async move {
            let started = Instant::now();
            let reply = self.client.ask(question).await;
            let (prompt, number) = (&question.prompt, question.try_number);
            let mut line = json!({
                "prompt": format!("{prompt}-{}", question.prompt_version),
                "try": number,
                "seconds": started.elapsed().as_secs(),
            });
            match &reply {
                Ok(Reply { text, usage }) => {
                    self.keep(&format!("{prompt}-try-{number}.txt"), text.as_bytes());
                    line["got"] = json!("an answer");
                    line["input_tokens"] = json!(usage.input_tokens);
                    line["output_tokens"] = json!(usage.output_tokens);
                    line["list_price_micro_dollars"] = json!(usage.cost_micro_dollars);
                }
                // The reason can hold words of the service, and with them the address of the account.
                Err(ModelError::Unavailable { why }) if !why.contains('@') => {
                    line["got"] = json!(format!("nobody can ask now: {why}"));
                }
                Err(error) => {
                    let kind = format!("{error:?}");
                    line["got"] = json!(kind.split([' ', '{']).next());
                }
            }
            println!("{line}");
            self.asked.lock().unwrap().push(line);
            reply
        })
    }
}
