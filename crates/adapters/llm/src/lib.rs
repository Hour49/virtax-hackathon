//! The AI client: time limit, reply cache, cost ledger and spend cap.

mod anthropic;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_core::secret::Secret;

#[derive(Debug)]
pub struct Settings {
    /// Holds the kept answers in `answers/`, and the ledger `spent.jsonl`.
    pub folder: PathBuf,
    /// Without it only kept answers come back: no key, no ledger, no network.
    pub paid: Option<Paid>,
}

/// All that a paid call needs, so that none of it can be missing.
#[derive(Debug)]
pub struct Paid {
    pub key: Secret<String>,
    /// By the name of the model. A model without a price isn't asked.
    pub prices: BTreeMap<String, Price>,
    pub cap_micro_dollars: u64,
}

/// Micro-dollars for a million tokens: $4 is `4_000_000`. The highest price that can apply.
#[derive(Debug, Clone, Copy)]
pub struct Price {
    pub input: u64,
    pub output: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    /// The client never makes this file: with a wrong path that would be "0 spent". The path is the
    /// full one, because a person has to find it.
    #[error(
        "there is no ledger at {path}. A person writes its first line, once, and ends it with a \
         line break: {{\"spent_before_micro_dollars\":0}} or, in place of the 0, what was spent before"
    )]
    NoLedger { path: PathBuf },
    /// Lines count from 1.
    #[error("line {line} of the ledger can't be read, so nobody knows how much is spent")]
    Damaged { line: usize },
    #[error("another process spends from this ledger")]
    InUse,
    #[error("the price of `{model}` is under 1,000 micro-dollars for a million tokens")]
    Price { model: String },
    #[error("the key is empty, or it can't be sent in a header")]
    Key,
    #[error("the folder can't be used: {why}")]
    Io { why: String },
}

/// Tests bring their own, so that none of them needs real time.
pub(crate) trait Wait: Send + Sync {
    #[expect(dead_code, reason = "nothing waits yet")]
    fn wait(&self, time: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

struct Sleep;

impl Wait for Sleep {
    fn wait(&self, time: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(time))
    }
}

pub struct Client {
    _wait: Arc<dyn Wait>,
}

impl Client {
    pub fn open(settings: Settings) -> Result<Self, OpenError> {
        Self::open_with(settings, anthropic::ADDRESS, Arc::new(Sleep))
    }

    /// `address` is scheme and host, without a path.
    pub(crate) fn open_with(
        _settings: Settings,
        _address: &str,
        wait: Arc<dyn Wait>,
    ) -> Result<Self, OpenError> {
        Ok(Self { _wait: wait })
    }

    /// Keeps an answer that wasn't paid here, to replay it: from a person or from a coding agent.
    pub fn keep(&self, _question: &Question, _reply: &Reply) -> io::Result<()> {
        Err(io::Error::other("not written yet"))
    }
}

impl Model for Client {
    fn ask<'a>(&'a self, _question: &'a Question) -> Answer<'a, Reply, ModelError> {
        let why = "not written yet".to_owned();
        Box::pin(async { Err(ModelError::Refused { why }) })
    }
}
