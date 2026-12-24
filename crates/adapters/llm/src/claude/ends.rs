//! What a run came to. The table in the spec has the same order.

use super::address;
use crate::LogLine;
use crate::anthropic::{BUSY, Got, fit};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io;
use std::process::ExitStatus;
use tracing::warn;
use yours_core::ports::model::{ModelError, Usage};

pub(super) struct Ended {
    pub status: io::Result<ExitStatus>,
    pub output: io::Result<Vec<u8>>,
    /// The beginning of what it said on stderr.
    pub noise: Vec<u8>,
}

/// The one line that `--output-format json` prints.
#[derive(Deserialize)]
struct Said {
    r#type: String,
    subtype: String,
    is_error: bool,
    num_turns: u64,
    stop_reason: Option<String>,
    /// The status of the service.
    api_error_status: Option<u16>,
    api_error: Option<String>,
    /// The answer, or words about an error.
    result: Option<String>,
    #[serde(default)]
    errors: Vec<String>,
    total_cost_usd: Option<f64>,
    #[serde(rename = "modelUsage")]
    models: BTreeMap<String, Tokens>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tokens {
    input_tokens: u64,
    cache_read_input_tokens: u64,
    cache_creation_input_tokens: u64,
    output_tokens: u64,
}

/// `address` is the one that nobody may get.
pub(super) fn judge(ended: Ended, model: &str, address: &str, line: &mut LogLine<'_>) -> Got {
    let shown = |words: &str| match address::is_in(words, address) {
        true => "[hidden]".to_owned(),
        false => fit(words),
    };
    let (code, said) = match read(ended) {
        Ok(read) => read,
        Err(Got::Lost(why)) => return Got::Lost(shown(&why)),
        Err(got) => return got,
    };
    line.status = said.api_error_status;
    let words = shown(&said.words());
    let got = said
        .free(&words)
        .unwrap_or_else(|| said.paid(code, model, |what| format!("{}: {words}", shown(what))));
    if let Got::Reply(usage, Ok(text)) = &got
        && address::is_in(text, address)
    {
        warn!("an answer had the address of the account in it, so nobody gets it");
        return Got::Reply(*usage, Err(ModelError::NoText));
    }
    got
}

/// The exit code and what it said, if both are there.
fn read(ended: Ended) -> Result<(i32, Said), Got> {
    let lost = |why: String| Got::Lost(format!("`claude` gave no result: {why}"));
    let output = ended.output.map_err(|error| lost(error.to_string()))?;
    let status = ended.status.map_err(|error| lost(error.to_string()))?;
    let code = status.code().ok_or_else(|| lost(status.to_string()))?;
    if code != 0 && output.is_empty() && ended.noise.starts_with(b"error: unknown option") {
        // It stops at the first word that it doesn't know, before it asks anything.
        let why = "this `claude` is too old: it doesn't know all of our words. A person updates it";
        return Err(Got::Unavailable(why.to_owned()));
    }
    let said: Said =
        serde_json::from_slice(&output).map_err(|error| lost(format!("{status}, {error}")))?;
    match said.r#type.as_str() {
        "result" => Ok((code, said)),
        other => Err(lost(format!("{status}, it is a `{other}`"))),
    }
}

impl Said {
    /// Without the answer of the AI.
    fn words(&self) -> String {
        let status = self
            .api_error_status
            .map(|status| format!("status {status}"));
        let result = match self.is_error || self.num_turns == 0 {
            true => self.result.clone(),
            false => None,
        };
        let parts = [status, self.api_error.clone(), result];
        let parts = parts.into_iter().flatten().chain(self.errors.clone());
        parts.collect::<Vec<_>>().join(", ")
    }

    /// `None` if it says none, or one that no answer has.
    fn cost(&self) -> Option<u64> {
        // The number has noise after its ninth digit, and rounding that up would add a micro-dollar.
        let billionths = (self.total_cost_usd? * 1e9).round();
        let is_possible = billionths.is_finite() && billionths >= 0.0;
        is_possible.then_some((billionths as u64).div_ceil(1_000))
    }

    /// The service didn't take the question, so the same one can come again. `None` if it may have been paid.
    fn free(&self, words: &str) -> Option<Got> {
        if self.cost() != Some(0) || !self.models.is_empty() {
            return None;
        }
        let (status, error) = (self.api_error_status, self.api_error.as_deref());
        if error == Some("no_credential") || status == Some(401) {
            let why = "`claude` is signed out. A person starts `claude` and signs in with /login";
            return Some(Got::Unavailable(format!("{why}: {words}")));
        }
        if error == Some("usage_limit_reached") {
            let why = "the limit of the account is reached";
            return Some(Got::Unavailable(format!("{why}: {words}")));
        }
        if status.is_some_and(|status| BUSY.contains(&status)) {
            return Some(Got::Busy(None));
        }
        let is_refused = status.is_some_and(|status| (300..500).contains(&status));
        (is_refused || self.num_turns == 0)
            .then(|| Got::Refused(format!("`claude` refused: {words}")))
    }

    fn paid(self, code: i32, model: &str, explain: impl Fn(&str) -> String) -> Got {
        let cost = self.cost();
        let lost = format!(
            "`claude` gave no answer that we can believe: exit code {code}, {}, stopped with {:?}, {} turns, \
             cost {:?}, models {:?}",
            self.subtype,
            self.stop_reason,
            self.num_turns,
            self.total_cost_usd,
            self.models.keys(),
        );
        let sum = |part: fn(&Tokens) -> u64| {
            let parts = self.models.values().map(part);
            parts.fold(0, u64::saturating_add)
        };
        let input = sum(|tokens| {
            let cache = tokens.cache_read_input_tokens;
            let cache = cache.saturating_add(tokens.cache_creation_input_tokens);
            cache.saturating_add(tokens.input_tokens)
        });
        let output = sum(|tokens| tokens.output_tokens);

        let is_good = code == 0 && self.subtype == "success" && !self.is_error;
        let is_ours = self.models.keys().eq([model]);
        let is_counted = input > 0 && output > 0 && cost > Some(0);
        let text = self.result.unwrap_or_default();
        let result = match self.stop_reason.as_deref() {
            Some("refusal") => Err(ModelError::NoText),
            Some("max_tokens") => Err(ModelError::CutOff),
            _ if self.api_error.as_deref() == Some("max_output_tokens") => Err(ModelError::CutOff),
            _ if is_good && text.is_empty() => Err(ModelError::NoText),
            // It was too long, was asked to go on, and this is only its last part.
            _ if is_good && self.num_turns > 1 => Err(ModelError::CutOff),
            Some("end_turn") if is_good && is_ours && is_counted => Ok(text),
            _ => return Got::Lost(explain(&lost)),
        };
        match cost {
            Some(cost_micro_dollars) => {
                let usage = Usage {
                    input_tokens: input,
                    output_tokens: output,
                    cost_micro_dollars,
                };
                Got::Reply(usage, result)
            }
            None => Got::Lost(explain(&lost)),
        }
    }
}
