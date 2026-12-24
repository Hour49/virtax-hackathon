//! The AI client: time limit, reply cache, cost ledger and spend cap.

mod answers;
mod anthropic;
mod claude;
mod ledger;
#[cfg(test)]
mod tests;

use crate::answers::Answers;
use crate::anthropic::{Got, Service};
pub use crate::claude::Claude;
use crate::ledger::Ledger;
use std::collections::{BTreeMap, HashMap};
use std::future::{Future, poll_fn};
use std::io;
use std::path::{Path, PathBuf};
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::Poll;
use std::time::Duration;
use tracing::{info, warn};
use yours_core::Answer;
use yours_core::ids::Hash;
use yours_core::ports::model::{Model, ModelError, Question, Reply, Usage};
use yours_core::secret::Secret;

/// For all requests of a question together, with the pauses between them.
const LIMIT: Duration = Duration::from_secs(600);
/// In seconds, before the second and the third request. The service can ask for another one.
const PAUSES: [u64; 2] = [5, 20];
/// If the service asks for more, we give up.
const LONGEST_PAUSE: u64 = 60;
/// The lowest public price (Haiku 5.5, December 2026). Under it a price is 0, in dollars, or for a
/// thousand tokens, and the cap would let far too much through.
const LOWEST_PRICE: u64 = 100_000;

#[derive(Debug)]
pub struct Settings {
    /// Holds the kept answers in `answers/`, and the ledger `spent.jsonl`. Edit the ledger only while
    /// no client runs. A client that finds another file there, or none, pays nothing until a restart.
    /// It knows its file by the length: a new one of the same length is noticed one call later.
    pub folder: PathBuf,
    /// Without it only kept answers come back: no key, no ledger, no network.
    pub paid: Option<Paid>,
}

/// All that a paid call needs, so that none of it can be missing.
#[derive(Debug)]
pub struct Paid {
    pub way: Way,
    /// By the name of the model. A model without a price isn't asked.
    pub prices: BTreeMap<String, Price>,
    pub cap_micro_dollars: u64,
}

/// Whom we ask. A kept answer comes back only on the way that it was asked on.
#[derive(Debug)]
pub enum Way {
    /// Anthropic's Messages API, with a key. Each answer is paid.
    Key(Secret<String>),
    /// The Claude Code command on this computer.
    Claude(Claude),
}

/// Micro-dollars for a million tokens: $4 is `4_000_000`. The highest price that can apply, so 1.1
/// times the public one if the workspace of the key is set to run in the US.
#[derive(Debug, Clone, Copy)]
pub struct Price {
    pub input: u64,
    pub output: u64,
}

impl Price {
    /// The cost is rounded up, once for both parts, so that no paid answer looks free.
    fn usage(self, input_tokens: u64, output_tokens: u64) -> Usage {
        let part = |tokens: u64, price: u64| u128::from(tokens) * u128::from(price);
        let cost = part(input_tokens, self.input).saturating_add(part(output_tokens, self.output));
        Usage {
            input_tokens,
            output_tokens,
            cost_micro_dollars: u64::try_from(cost.div_ceil(1_000_000)).unwrap_or(u64::MAX),
        }
    }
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
    #[error(
        "the price of `{model}` is under 100,000 micro-dollars for a million tokens, or output costs \
         less than input"
    )]
    Price { model: String },
    #[error("the key is empty, or it has a character that no key has, such as a blank")]
    Key,
    /// It would be looked for in the empty folder that it runs in.
    #[error("the path of `claude` has to start with `/`: {}", path.display())]
    Program { path: PathBuf },
    /// It is another place for `claude` than for us.
    #[error("the path of the folder with the sign-in of `claude` has to start with `/`: {}", path.display())]
    Config { path: PathBuf },
    #[error("the e-mail address of the account of `claude` is missing, or it is none")]
    Address,
    #[error("the folder in which `claude` runs can't be used: {}: {why}", path.display())]
    Scratch { path: PathBuf, why: String },
    /// The ledger, or what an encrypted connection needs from this computer.
    #[error("the client can't start: {why}")]
    Io { why: String },
}

/// Tests bring their own, so that none of them needs real time.
pub(crate) trait Wait: Send + Sync {
    fn wait(&self, time: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

struct Sleep;

impl Wait for Sleep {
    fn wait(&self, time: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(time))
    }
}

/// Equal questions at the same moment share one. Whoever holds it asks, and leaves the result here.
type Turn = tokio::sync::Mutex<Option<Result<Reply, ModelError>>>;

pub struct Client {
    answers: Answers,
    spender: Option<Spender>,
    turns: Mutex<HashMap<Hash, Weak<Turn>>>,
}

impl Client {
    pub fn open(settings: Settings) -> Result<Self, OpenError> {
        Self::open_with(settings, anthropic::ADDRESS, Arc::new(Sleep))
    }

    /// `address` is scheme and host, without a path.
    pub(crate) fn open_with(
        settings: Settings,
        address: &str,
        wait: Arc<dyn Wait>,
    ) -> Result<Self, OpenError> {
        let Settings { folder, paid } = settings;
        let spender = paid.map(|paid| Spender::open(paid, &folder, address, wait));
        Ok(Self {
            answers: Answers::new(&folder),
            spender: spender.transpose()?,
            turns: Mutex::default(),
        })
    }

    /// Keeps an answer that wasn't paid here, to replay it: from a person or from a coding agent.
    pub fn keep(&self, question: &Question, reply: &Reply) -> io::Result<()> {
        let (name, _) = self.write(question);
        self.answers.keep(&name, reply)
    }

    fn write(&self, question: &Question) -> (Hash, String) {
        let asked = self.spender.as_ref().map(|spender| &spender.asked);
        match asked {
            Some(Asked::Claude(_)) => anthropic::write_for(claude::WAY, question),
            Some(Asked::Service(_)) | None => anthropic::write(question),
        }
    }

    fn turn(&self, name: &Hash) -> Arc<Turn> {
        let mut turns = lock(&self.turns);
        // An entry stays behind if all who asked gave up.
        turns.retain(|_, turn| turn.strong_count() > 0);
        let turn = turns.get(name).and_then(Weak::upgrade).unwrap_or_default();
        turns.insert(name.clone(), Arc::downgrade(&turn));
        turn
    }

    /// The way of one question, from looking for a kept answer to writing its cost.
    async fn answer(&self, body: &str, line: &mut LogLine<'_>) -> Result<Reply, ModelError> {
        let (question, name) = (line.question, line.name);
        let kept = self.answers.find(name).map_err(|error| {
            // Asking again would pay again, and could give another answer.
            refused(format!(
                "the kept answer {name}.json can't be read: {error}. A person has to delete it"
            ))
        })?;
        if let Some(reply) = kept {
            return Ok(reply);
        }
        let spender = self.spender.as_ref().ok_or_else(|| {
            refused(format!(
                "there is no kept answer {name}.json, and paid calls are off"
            ))
        })?;
        let price = spender.prices.get(&question.model);
        let price = *price.ok_or_else(|| refused(format!("`{}` has no price", question.model)))?;

        // From here on the whole amount counts, until `settle`. So it also counts if the asker gives
        // up, the time is over or the answer is lost.
        let most = match &spender.asked {
            Asked::Service(_) => anthropic::most(question, body, price),
            Asked::Claude(_) => claude::most(question, body, price),
        };
        let call = lock(&spender.ledger).reserve(most, name, question)?;
        line.cost = most;
        let limit = spender.wait.wait(LIMIT);
        let got = unless(limit, spender.ask(body, price, line)).await;
        let (usage, result) = match got.ok_or(ModelError::TimedOut)? {
            Got::Reply(usage, result) => (usage, result),
            Got::Busy(_) => (price.usage(0, 0), Err(ModelError::Busy)),
            Got::Unavailable(why) => (price.usage(0, 0), Err(ModelError::Unavailable { why })),
            Got::Refused(why) => (price.usage(0, 0), Err(refused(why))),
            Got::Lost(why) => return Err(ModelError::Lost { why }),
        };
        let result = result.map(|text| Reply { text, usage });
        // The answer goes first: after a crash in between it is there, and too much is counted.
        let kept = match &result {
            Ok(reply) => self.answers.keep(name, reply),
            Err(_) => Ok(()),
        };
        let mut ledger = lock(&spender.ledger);
        ledger.settle(call, usage, line.request_id.clone());
        if let Err(error) = kept {
            // Whoever asks the same again would pay again.
            ledger.stop(&format!("a paid answer can't be kept: {error}"));
        }
        line.cost = usage.cost_micro_dollars;
        line.usage = Some(usage);
        result
    }
}

impl Model for Client {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async move {
            let (name, body) = self.write(question);
            let mut line = LogLine::new(self, question, &name);
            let turn = self.turn(&name);
            let mut shared = turn.lock().await;
            let result = match &*shared {
                Some(result) => result.clone(),
                None => {
                    let result = self.answer(&body, &mut line).await;
                    // Only the one who paid gets the cost, so that adding up stays right.
                    *shared = Some(result.clone().map(|mut reply| {
                        reply.usage.cost_micro_dollars = 0;
                        reply
                    }));
                    // Whoever comes later asks anew.
                    lock(&self.turns).remove(&name);
                    result
                }
            };
            line.outcome = outcome(&result);
            result
        })
    }
}

enum Asked {
    Service(Service),
    Claude(Claude),
}

/// All that a paid call needs.
struct Spender {
    asked: Asked,
    prices: BTreeMap<String, Price>,
    ledger: Mutex<Ledger>,
    wait: Arc<dyn Wait>,
}

impl Spender {
    fn open(
        paid: Paid,
        folder: &Path,
        address: &str,
        wait: Arc<dyn Wait>,
    ) -> Result<Self, OpenError> {
        for (model, price) in &paid.prices {
            // Output is never the cheaper one, so then the two are swapped.
            if price.input < LOWEST_PRICE || price.output < price.input {
                let model = model.clone();
                return Err(OpenError::Price { model });
            }
        }
        let open_ledger = || Ledger::open(folder, paid.cap_micro_dollars);
        let (asked, ledger) = match paid.way {
            Way::Key(key) => (Asked::Service(Service::open(address, key)?), open_ledger()?),
            Way::Claude(claude) => {
                claude.check()?;
                // The ledger goes first. If another process has it, that one may be running `claude` in the
                // folders that we would remove.
                let ledger = open_ledger()?;
                (Asked::Claude(claude.open()?), ledger)
            }
        };
        Ok(Self {
            asked,
            prices: paid.prices,
            ledger: Mutex::new(ledger),
            wait,
        })
    }

    /// Asks again only while the service is busy: any other request may have been paid.
    async fn ask(&self, body: &str, price: Price, line: &mut LogLine<'_>) -> Got {
        let mut pauses = PAUSES.into_iter();
        loop {
            line.requests += 1;
            (line.status, line.request_id) = (None, None);
            let got = match &self.asked {
                Asked::Service(service) => service.ask(body, price, line).await,
                Asked::Claude(claude) => claude.ask(line.question, body, price, line).await,
            };
            let (Got::Busy(seconds), Some(pause)) = (&got, pauses.next()) else {
                return got;
            };
            let pause = seconds.unwrap_or(pause);
            if pause > LONGEST_PAUSE {
                return got;
            }
            let (question, status) = (line.short_name(), line.status);
            warn!(question, status, pause, "the AI is busy, so we ask again");
            self.wait.wait(Duration::from_secs(pause)).await;
        }
    }
}

/// The line in the log about one question. It is written when this goes away, so also if the asker
/// gives up. It never has the reason of a refusal, because that can hold words of the service.
struct LogLine<'a> {
    client: &'a Client,
    question: &'a Question,
    name: &'a Hash,
    outcome: &'static str,
    requests: u32,
    /// Status and ID of the last request.
    status: Option<u16>,
    request_id: Option<String>,
    /// What the service counted.
    usage: Option<Usage>,
    /// What this question added to all that is spent, in micro-dollars.
    cost: u64,
}

impl<'a> LogLine<'a> {
    fn new(client: &'a Client, question: &'a Question, name: &'a Hash) -> Self {
        Self {
            client,
            question,
            name,
            outcome: "given up",
            requests: 0,
            status: None,
            request_id: None,
            usage: None,
            cost: 0,
        }
    }

    fn short_name(&self) -> &'a str {
        self.name.as_str().get(..12).unwrap_or_default()
    }
}

impl Drop for LogLine<'_> {
    fn drop(&mut self) {
        let spender = self.client.spender.as_ref();
        info!(
            question = self.short_name(),
            prompt = self.question.prompt,
            prompt_version = self.question.prompt_version,
            try_number = self.question.try_number,
            model = self.question.model,
            outcome = self.outcome,
            requests = self.requests,
            status = self.status,
            request_id = self.request_id,
            input_tokens = self.usage.map(|usage| usage.input_tokens),
            output_tokens = self.usage.map(|usage| usage.output_tokens),
            cost_micro_dollars = self.cost,
            spent_micro_dollars = spender.map(|spender| lock(&spender.ledger).spent()),
            "asked the AI"
        );
    }
}

fn outcome(result: &Result<Reply, ModelError>) -> &'static str {
    match result {
        Ok(_) => "answer",
        Err(ModelError::CapReached) => "cap reached",
        Err(ModelError::CutOff) => "cut off",
        Err(ModelError::NoText) => "no text",
        Err(ModelError::Busy) => "busy",
        Err(ModelError::TimedOut) => "timed out",
        Err(ModelError::Lost { .. }) => "lost",
        Err(ModelError::Unavailable { .. }) => "unavailable",
        Err(ModelError::Refused { .. }) => "refused",
    }
}

fn refused(why: String) -> ModelError {
    ModelError::Refused { why }
}

/// Nothing panics between two changes that belong together, so what is inside is whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The result of the work, or `None` if the limit is over first.
async fn unless<T>(limit: impl Future<Output = ()>, work: impl Future<Output = T>) -> Option<T> {
    let (mut limit, mut work) = (pin!(limit), pin!(work));
    poll_fn(|context| match work.as_mut().poll(context) {
        Poll::Ready(result) => Poll::Ready(Some(result)),
        Poll::Pending => limit.as_mut().poll(context).map(|()| None),
    })
    .await
}
