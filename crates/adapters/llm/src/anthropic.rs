//! All that depends on the provider: Anthropic's Messages API.

use crate::{LogLine, OpenError, Price, refused};
use reqwest::header::HeaderValue;
use reqwest::{Response, redirect, retry};
use serde::Deserialize;
use serde_json::Value;
use std::error::Error;
use std::iter::successors;
use std::time::Duration;
use yours_core::ids::Hash;
use yours_core::ports::model::{ModelError, Question, Usage};
use yours_core::secret::Secret;

/// Scheme and host. Tests bring their own, so that nothing ever reaches the real service.
pub(crate) const ADDRESS: &str = "https://api.anthropic.com";
const VERSION: &str = "2026-10-21";
/// The service has no time now. 529 is its own number for that.
const BUSY: [u16; 3] = [429, 503, 529];
/// The code of a 429 that lasts until next month, so asking again is no use.
const MONTH_IS_SPENT: &str = "enforced_spend_limit_reached";
/// In bytes. A real reply is far smaller.
const MAX_REPLY: usize = 4 << 20;
/// In characters.
const MAX_WHY: usize = 200;

/// The name under which the answer is kept, and the body that is sent. The whole body is in the name,
/// so a setting that is added later can't be forgotten there.
pub(crate) fn write(question: &Question) -> (Hash, String) {
    // Written by hand, because the names of all kept answers depend on the order of the fields.
    let text = |text: &str| Value::from(text).to_string();
    let body = format!(
        r#"{{"model":{},"max_tokens":{},"system":{},"messages":[{{"role":"user","content":{}}}]}}"#,
        text(&question.model),
        question.max_answer_tokens,
        text(&question.instructions),
        text(&question.input),
    );
    let name = format!(
        r#"["anthropic {VERSION}",{},{},{},{body}]"#,
        text(&question.prompt),
        question.prompt_version,
        question.try_number,
    );
    (Hash::of(name.as_bytes()), body)
}

/// The most that a question can cost. A token is at least one byte, 1,000 more are for what the
/// service adds, and thinking counts inside `max_tokens`.
pub(crate) fn most(question: &Question, body: &str, price: Price) -> u64 {
    let input = body.len() as u64 + 1_000;
    let usage = price.usage(input, question.max_answer_tokens.into());
    usage.cost_micro_dollars
}

/// What one request came to, and what it counts.
pub(crate) enum Got {
    /// It counts what the service says, also if the text is no use.
    Reply(Usage, Result<String, ModelError>),
    /// It counts nothing. The service can say how many seconds to wait.
    Busy(Option<u64>),
    /// It counts nothing.
    Refused(String),
    /// Nobody knows if it was paid, so all that was reserved counts.
    Lost(String),
}

#[derive(Deserialize)]
struct Message {
    content: Vec<Block>,
    stop_reason: String,
    usage: Tokens,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    /// Thinking, and whatever the service adds one day.
    #[serde(other)]
    Other,
}

/// We never ask for the prompt cache, so `input_tokens` is all of the input.
#[derive(Deserialize)]
struct Tokens {
    input_tokens: u64,
    output_tokens: u64,
}

pub(crate) struct Service {
    http: reqwest::Client,
    url: String,
    key: Secret<String>,
}

impl Service {
    pub fn open(address: &str, key: Secret<String>) -> Result<Self, OpenError> {
        if key.expose().is_empty() || HeaderValue::from_str(key.expose()).is_err() {
            return Err(OpenError::Key);
        }
        let http = reqwest::Client::builder()
            // The key would travel along.
            .redirect(redirect::Policy::none())
            // A repeat can cost money, so only `Spender` decides about it.
            .retry(retry::never())
            // A variable in the environment must not send the key and the questions somewhere else.
            .no_proxy()
            // An answer can take minutes, and some networks close a silent connection.
            .tcp_keepalive(Duration::from_secs(15))
            .build()
            .map_err(|error| OpenError::Io {
                why: reasons(&error),
            })?;
        let url = format!("{address}/v1/messages");
        Ok(Self { http, url, key })
    }

    /// One request. Status and ID go to `line` as soon as they are known.
    pub async fn ask(&self, body: &str, price: Price, line: &mut LogLine<'_>) -> Got {
        let request = self
            .http
            .post(&self.url)
            .bearer_auth(self.key.expose())
            .header("anthropic-version", VERSION)
            .header("content-type", "application/json")
            .body(body.to_owned());
        let mut response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                let why = self.shown(&reasons(&error));
                // Without a connection the request never went out.
                return match error.is_connect() {
                    true => Got::Refused(why),
                    false => Got::Lost(why),
                };
            }
        };
        let status = response.status().as_u16();
        let header = |name| response.headers().get(name)?.to_str().ok();
        let seconds = header("retry-after").and_then(|seconds| seconds.parse().ok());
        line.status = Some(status);
        line.request_id = header("request-id").map(|id| self.shown(id));
        let why = |words: &[&str]| {
            let status = format!("status {status}");
            let mut parts = vec![&status, line.request_id.as_deref().unwrap_or_default()];
            parts.extend(words);
            parts.retain(|part| !part.is_empty());
            self.shown(&parts.join(", "))
        };
        let body = match read(&mut response).await {
            Ok(body) => body,
            Err(words) => return Got::Lost(why(&[&words])),
        };
        if status == 200 {
            return message(&body, price, why);
        }

        // The status decides. The words of the service only help the owner.
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        let word = |path| {
            let word = body.pointer(path).and_then(Value::as_str);
            word.unwrap_or_default()
        };
        let code = word("/error/details/error_code");
        let why = why(&[word("/error/type"), code, word("/error/message")]);
        if BUSY.contains(&status) && code != MONTH_IS_SPENT {
            Got::Busy(seconds)
        } else if (300..500).contains(&status) {
            Got::Refused(why)
        } else {
            Got::Lost(why)
        }
    }

    /// Words from outside, as an error, the log and the ledger may show them. The key goes first: a
    /// cut could leave half of it.
    fn shown(&self, words: &str) -> String {
        let words = words.replace(self.key.expose(), "[hidden]");
        let escaped = words.chars().flat_map(|c| match c.is_control() {
            true => c.escape_default().collect(),
            false => vec![c],
        });
        escaped.take(MAX_WHY).collect()
    }
}

/// The whole body of a reply.
async fn read(response: &mut Response) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(part) = response.chunk().await.map_err(|error| reasons(&error))? {
        body.extend_from_slice(&part);
        if body.len() > MAX_REPLY {
            return Err("the reply is over 4 MiB".to_owned());
        }
    }
    Ok(body)
}

/// A reply with status 200.
fn message(body: &[u8], price: Price, why: impl Fn(&[&str]) -> String) -> Got {
    let message: Message = match serde_json::from_slice(body) {
        Ok(message) => message,
        Err(error) => return Got::Lost(why(&["the reply can't be read", &error.to_string()])),
    };
    let texts = message.content.into_iter().filter_map(|block| match block {
        Block::Text { text } => Some(text),
        Block::Other => None,
    });
    let text: String = texts.collect();
    let result = match message.stop_reason.as_str() {
        "end_turn" if !text.is_empty() => Ok(text),
        "max_tokens" | "model_context_window_exceeded" => Err(ModelError::CutOff),
        reason => {
            let words = format!("there is no answer, and it stopped with `{reason}`");
            Err(refused(why(&[&words])))
        }
    };
    let Tokens {
        input_tokens,
        output_tokens,
    } = message.usage;
    Got::Reply(price.usage(input_tokens, output_tokens), result)
}

/// An HTTP error says little by itself. What happened is in the errors behind it.
fn reasons(error: &reqwest::Error) -> String {
    let first: &(dyn Error + 'static) = error;
    let all = successors(Some(first), |error| (*error).source());
    let all: Vec<_> = all.map(ToString::to_string).collect();
    all.join(": ")
}
