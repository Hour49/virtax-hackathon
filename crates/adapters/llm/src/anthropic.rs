//! All that depends on the provider: Anthropic's Messages API.

use crate::{LogLine, OpenError, Price};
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
/// The first word in the name of a kept answer.
const WAY: &str = "anthropic 2026-10-21";
/// The service has no time now. 529 is its own number for that.
pub(crate) const BUSY: [u16; 3] = [429, 503, 529];
/// The code of a 429 that lasts until next month, so asking again is no use.
const MONTH_IS_SPENT: &str = "enforced_spend_limit_reached";
/// In bytes. A real reply is far smaller.
const MAX_REPLY: usize = 4 << 20;
/// In characters.
const MAX_WHY: usize = 200;

/// The name under which the answer is kept, and the body that is sent. The whole body is in the name,
/// so a setting that is added later can't be forgotten there.
pub(crate) fn write(question: &Question) -> (Hash, String) {
    write_for(WAY, question)
}

/// The same for another way to the AI.
pub(crate) fn write_for(way: &str, question: &Question) -> (Hash, String) {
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
        r#"["{way}",{},{},{},{body}]"#,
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
    /// It counts nothing, and any other question would get the same.
    Unavailable(String),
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

/// All but the last one are input. We never ask for the prompt cache, so the two for it should be 0 or
/// `null`. If they aren't, they count like other input, though writing to the cache costs more.
#[derive(Deserialize)]
struct Tokens {
    input_tokens: u64,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    output_tokens: u64,
}

impl Tokens {
    fn input(&self) -> u64 {
        let cache = [
            self.cache_creation_input_tokens,
            self.cache_read_input_tokens,
        ];
        let cache = cache.into_iter().flatten();
        cache.fold(self.input_tokens, u64::saturating_add)
    }
}

pub(crate) struct Service {
    http: reqwest::Client,
    url: String,
    key: Secret<String>,
}

impl Service {
    pub fn open(address: &str, key: Secret<String>) -> Result<Self, OpenError> {
        check_key(&key)?;
        let http = reqwest::Client::builder()
            // The key would travel along.
            .redirect(redirect::Policy::none())
            // A repeat can cost money, so only `Spender` decides about it.
            .retry(retry::never())
            // A variable in the environment must not send the key and the questions somewhere else.
            .no_proxy()
            // The service closes a connection that nobody uses. A question that is on its way there at
            // that moment is lost and counts in full, so each request gets a new one.
            .pool_max_idle_per_host(0)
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
        } else if status == 401 || code == MONTH_IS_SPENT {
            Got::Unavailable(why)
        } else if (300..500).contains(&status) {
            Got::Refused(why)
        } else {
            Got::Lost(why)
        }
    }

    fn shown(&self, words: &str) -> String {
        shown(words, &self.key)
    }
}

/// The service gets a key without the blanks around it. If it repeats that one in an error, `shown` would
/// look for another text and not hide it.
fn check_key(key: &Secret<String>) -> Result<(), OpenError> {
    let is_letter = |byte: u8| byte.is_ascii_graphic();
    match !key.expose().is_empty() && key.expose().bytes().all(is_letter) {
        true => Ok(()),
        false => Err(OpenError::Key),
    }
}

/// Words from outside, as an error, the log and the ledger may show them. The key goes first: a cut could
/// leave half of it.
fn shown(words: &str, key: &Secret<String>) -> String {
    fit(&words.replace(key.expose(), "[hidden]"))
}

/// Short, and without control characters.
pub(crate) fn fit(words: &str) -> String {
    let escaped = words.chars().flat_map(|c| match c.is_control() {
        true => c.escape_default().collect(),
        false => vec![c],
    });
    escaped.take(MAX_WHY).collect()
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
    let (input, output) = (message.usage.input(), message.usage.output_tokens);
    if !text.is_empty() && (input == 0 || output == 0) {
        // No text is free, so nobody knows what this one costs.
        return Got::Lost(why(&["there is a text, but it counts 0 tokens"]));
    }
    let result = match message.stop_reason.as_str() {
        "end_turn" if !text.is_empty() => Ok(text),
        // It declines, or it has nothing to say. What it wrote before it declined is no answer.
        "refusal" | "end_turn" => Err(ModelError::NoText),
        "max_tokens" | "model_context_window_exceeded" => Err(ModelError::CutOff),
        // We ask for nothing that stops in another way. It is paid, so it is not refused.
        reason => {
            let words = format!("there is no answer, and it stopped with `{reason}`");
            let why = why(&[&words]);
            Err(ModelError::Lost { why })
        }
    };
    Got::Reply(price.usage(input, output), result)
}

/// An HTTP error says little by itself. What happened is in the errors behind it.
fn reasons(error: &reqwest::Error) -> String {
    let first: &(dyn Error + 'static) = error;
    let all = successors(Some(first), |error| (*error).source());
    let all: Vec<_> = all.map(ToString::to_string).collect();
    all.join(": ")
}
