//! What a test needs around the client: a folder with a ledger, the service, and time that stands still.

use super::server::{Act, Request, Server, send, whole};
use crate::{Client, OpenError, Paid, Price, Settings, Wait, Way};
use std::collections::BTreeMap;
use std::fs;
use std::future::{Future, pending, ready};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tokio::sync::{Notify, watch};
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_core::secret::Secret;

pub const KEY: &str = "the-key-that-must-stay-hidden";
/// What somebody spent before the client. It is in the first line of every ledger.
pub const BEFORE: u64 = 1_000_000;
/// A whole answer of the server: 412 tokens at 4 micro-dollars, and 95 at 20.
pub const COST: u64 = 3_548;
/// A cap that no test reaches.
pub const PLENTY: u64 = 1_000_000_000;
const LIMIT: Duration = Duration::from_secs(600);
/// The question that finds out how much is spent.
const PROBE: &str = "how much is left?";

pub fn question(input: &str) -> Question {
    Question {
        model: "a-model".to_owned(),
        prompt: "wish-change".to_owned(),
        prompt_version: 3,
        instructions: "Answer in the format.".to_owned(),
        input: input.to_owned(),
        try_number: 1,
        max_answer_tokens: 100,
    }
}

/// The suite of the port also asks a model with an `x` after its name. The price of the odd one is
/// no whole number of micro-dollars for a token, so rounding shows.
pub fn prices() -> BTreeMap<String, Price> {
    let price = |input, output| Price { input, output };
    BTreeMap::from([
        ("a-model".to_owned(), price(4_000_000, 20_000_000)),
        ("a-modelx".to_owned(), price(4_000_000, 20_000_000)),
        ("an-odd-model".to_owned(), price(1_234_567, 7_654_321)),
    ])
}

/// The most that a question can cost, rounded up: a token is at least one byte of the body, and
/// 1,000 more are for what the service adds.
pub fn reserved(question: &Question) -> u64 {
    let text = |text: &str| serde_json::to_string(text).unwrap();
    let body = format!(
        r#"{{"model":{},"max_tokens":{},"system":{},"messages":[{{"role":"user","content":{}}}]}}"#,
        text(&question.model),
        question.max_answer_tokens,
        text(&question.instructions),
        text(&question.input),
    );
    let Price { input, output } = prices()[&question.model];
    let most = (body.len() as u64 + 1_000) * input + u64::from(question.max_answer_tokens) * output;
    most.div_ceil(1_000_000)
}

/// The client's waiting. The limit comes when the test says so. A wait between two requests is over
/// at once, or never if `holds`. Tokio's paused clock doesn't fit here: with real sockets it jumps
/// ahead whenever everybody waits for the network.
pub struct Time {
    waits: watch::Sender<Vec<u64>>,
    limit: Notify,
    holds: bool,
}

impl Time {
    pub fn new() -> Self {
        Self {
            waits: watch::Sender::new(Vec::new()),
            limit: Notify::new(),
            holds: false,
        }
    }

    /// All waits that have begun, in seconds.
    pub fn waits(&self) -> Vec<u64> {
        self.waits.borrow().clone()
    }

    /// Waits until so many waits have begun.
    pub async fn began(&self, count: usize) {
        let mut waits = self.waits.subscribe();
        let _ = waits.wait_for(|all| all.len() >= count).await;
    }

    pub fn reach_the_limit(&self) {
        self.limit.notify_waiters();
    }
}

impl Wait for Time {
    fn wait(&self, time: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        assert_eq!(time.subsec_nanos(), 0, "whole seconds");
        self.waits.send_modify(|all| all.push(time.as_secs()));
        if time == LIMIT {
            Box::pin(self.limit.notified())
        } else if self.holds {
            Box::pin(pending())
        } else {
            Box::pin(ready(()))
        }
    }
}

/// What it comes to without any help from outside, in a hundred turns.
pub async fn soon<T>(work: impl Future<Output = T>) -> Option<T> {
    let turns = async {
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
    };
    tokio::select! {
        biased;
        value = work => Some(value),
        () = turns => None,
    }
}

/// Goes away with the test.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::SeqCst);
        let name = format!("yours-llm-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        // From a run that was stopped, whose process had the same number.
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct World {
    pub server: Server,
    pub time: Arc<Time>,
    folder: Folder,
}

impl World {
    /// The service does what `script` says. A person has written the first line of the ledger.
    pub async fn new(script: impl Fn(usize, &Request) -> Act + Send + Sync + 'static) -> Self {
        // The probe is refused, because then it costs nothing.
        let script = move |number, request: &Request| match request.body.contains(PROBE) {
            true => send(400, "", "{}"),
            false => script(number, request),
        };
        let world = Self {
            server: Server::start(Arc::new(script)).await,
            time: Arc::new(Time::new()),
            folder: Folder::new(),
        };
        let first = format!("{{\"spent_before_micro_dollars\":{BEFORE}}}\n");
        fs::write(world.ledger(), first).unwrap();
        world
    }

    /// The first request gets the first of these, and so on. All later ones get a whole answer.
    pub async fn playing(acts: Vec<Act>) -> Self {
        Self::new(move |number, _| acts.get(number - 1).cloned().unwrap_or_else(whole)).await
    }

    pub fn holding_every_wait(mut self) -> Self {
        Arc::get_mut(&mut self.time).unwrap().holds = true;
        self
    }

    pub fn settings(&self, cap_micro_dollars: u64) -> Settings {
        Settings {
            folder: self.folder.0.clone(),
            paid: Some(Paid {
                way: Way::Key(Secret::new(KEY.to_owned())),
                prices: prices(),
                cap_micro_dollars,
            }),
        }
    }

    pub fn open(&self, settings: Settings) -> Result<Client, OpenError> {
        Client::open_with(settings, &self.server.address, self.time.clone())
    }

    pub fn client(&self) -> Client {
        self.open(self.settings(PLENTY)).unwrap()
    }

    /// It has no key and no money.
    pub fn reader(&self) -> Client {
        let folder = self.folder.0.clone();
        self.open(Settings { folder, paid: None }).unwrap()
    }

    pub fn ledger(&self) -> PathBuf {
        self.folder.0.join("spent.jsonl")
    }

    pub fn answer(&self, name: &str) -> PathBuf {
        self.folder.0.join("answers").join(format!("{name}.json"))
    }

    /// The names of all kept answers.
    pub fn answers(&self) -> Vec<String> {
        let files = fs::read_dir(self.folder.0.join("answers")).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        names
            .map(|name| name.strip_suffix(".json").unwrap().to_owned())
            .collect()
    }

    /// Every request but the probes.
    pub fn asked(&self) -> Vec<Request> {
        let mut requests = self.server.requests();
        requests.retain(|request| !request.body.contains(PROBE));
        requests
    }

    /// After a restart, with a cap that has exactly enough room for this question if so much is spent.
    /// It is `CapReached` if more is spent. Else it is asked, and the service refuses it.
    pub async fn ask_with_room_after(&self, spent: u64) -> Result<Reply, ModelError> {
        let probe = Question {
            model: "an-odd-model".to_owned(),
            ..question(PROBE)
        };
        let settings = self.settings(spent + reserved(&probe));
        self.open(settings).unwrap().ask(&probe).await
    }

    /// Checks to the micro-dollar what counts as spent.
    pub async fn assert_spent(&self, amount: u64, case: &str) {
        let one_less = self.ask_with_room_after(amount - 1).await;
        let too_low = format!("{case}: less than {amount} counts as spent");
        assert_eq!(one_less, Err(ModelError::CapReached), "{too_low}");
        let enough = self.ask_with_room_after(amount).await;
        let is_asked = matches!(enough, Err(ModelError::Refused { .. }));
        assert!(
            is_asked,
            "{case}: more than {amount} counts as spent: {enough:?}"
        );
    }
}
