//! What `tests.rs` leaves open: a disk that fails, a file that somebody changed, an asker that gives
//! up, and one that comes after a failure.

// The helpers of `tests.rs`, which keeps them private. Only a part of them is needed here.
#[allow(dead_code, clippy::duplicate_mod)]
#[path = "../tests/log.rs"]
mod log;
#[allow(dead_code, clippy::duplicate_mod)]
#[path = "../tests/server.rs"]
mod server;

use self::log::Log;
use self::server::{Act, Request, Server, WHOLE, busy, send, whole};
use super::{Ledger, add_up, not_locked};
use crate::{Client, OpenError, Paid, Price, Settings, Sleep, anthropic, lock, unless};
use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::future::ready;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, MutexGuard, OnceLock};
use tracing::Level;
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_core::secret::Secret;

const KEY: &str = "the-key-that-must-stay-hidden";
const PRICE: Price = Price {
    input: 4_000_000,
    output: 20_000_000,
};
/// What a whole answer of the server costs.
const COST: u64 = 3_548;

fn question(input: &str) -> Question {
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

fn most(question: &Question) -> u64 {
    anthropic::most(question, &anthropic::write(question).1, PRICE)
}

/// A folder with a ledger, and the service. The folder goes away with the test.
struct World {
    folder: PathBuf,
    server: Server,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl World {
    async fn new(
        test: &str,
        script: impl Fn(usize, &Request) -> Act + Send + Sync + 'static,
    ) -> Self {
        let folder = format!("yours-llm-ledger-{}-{test}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let first = "{\"spent_before_micro_dollars\":0}\n";
        fs::write(folder.join("spent.jsonl"), first).unwrap();
        let server = Server::start(Arc::new(script)).await;
        Self { folder, server }
    }

    fn client(&self) -> Client {
        let paid = Paid {
            key: Secret::new(KEY.to_owned()),
            prices: BTreeMap::from([("a-model".to_owned(), PRICE)]),
            cap_micro_dollars: 1_000_000_000,
        };
        let settings = Settings {
            folder: self.folder.clone(),
            paid: Some(paid),
        };
        Client::open_with(settings, &self.server.address, Arc::new(Sleep)).unwrap()
    }
}

fn ledger(client: &Client) -> MutexGuard<'_, Ledger> {
    lock(&client.spender.as_ref().unwrap().ledger)
}

/// Like a full disk: from now on nothing can be written.
fn break_it(client: &Client) {
    ledger(client).file = Ok(File::open("Cargo.toml").unwrap());
}

async fn why(client: &Client, input: &str) -> String {
    let answer = client.ask(&question(input)).await;
    let Err(ModelError::Refused { why }) = answer else {
        panic!("this should be refused: {answer:?}");
    };
    why
}

async fn assert_nothing_is_paid(client: &Client, world: &World) {
    let before = world.server.requests().len();
    for input in ["new", "new", "another"] {
        let why = why(client, input).await;
        assert!(why.contains("until a restart"), "{why}");
    }
    // It isn't tried again, or a disk with room again would let the next one through.
    assert!(ledger(client).file.is_err());
    assert_eq!(world.server.requests().len(), before);
}

#[tokio::test]
async fn without_a_reservation_on_the_disk_nothing_is_asked() {
    let (log, _guard) = Log::start();
    let world = World::new("reservation", |_, _| whole()).await;
    let client = world.client();
    client.ask(&question("kept")).await.unwrap();
    break_it(&client);
    assert_nothing_is_paid(&client, &world).await;
    assert_eq!(log.lines(Level::ERROR).len(), 1);
    let kept = client.ask(&question("kept")).await.unwrap();
    assert_eq!(kept.text, "the code");

    drop(client);
    let client = world.client();
    assert_eq!(ledger(&client).spent(), COST);
    client.ask(&question("new")).await.unwrap();
}

#[tokio::test]
async fn a_cost_that_cant_be_written_counts_in_full() {
    // The disk fails while the service writes its answer.
    let client = Arc::new(OnceLock::<Client>::new());
    let broken = Arc::clone(&client);
    let world = World::new("cost", move |_, _| {
        break_it(broken.get().unwrap());
        whole()
    })
    .await;
    let client = client.get_or_init(|| world.client());
    // It is paid, so the one who asked gets it.
    let answer = client.ask(&question("a")).await.unwrap();
    assert_eq!(answer.usage.cost_micro_dollars, COST);
    assert_nothing_is_paid(client, &world).await;
    assert_eq!(ledger(client).spent(), most(&question("a")));

    let client = world.client();
    assert_eq!(ledger(&client).spent(), most(&question("a")));
    let kept = client.ask(&question("a")).await.unwrap();
    assert_eq!(kept.usage.cost_micro_dollars, 0);
}

#[tokio::test]
async fn a_paid_answer_that_cant_be_kept_still_comes() {
    let (log, _guard) = Log::start();
    // While the service answers, something else takes the name of the file.
    let (name, _) = anthropic::write(&question("a"));
    let folder = Arc::new(OnceLock::<PathBuf>::new());
    let answers = Arc::clone(&folder);
    let world = World::new("keep", move |_, _| {
        let taken = answers.get().unwrap().join(format!("{name}.json"));
        fs::create_dir_all(taken).unwrap();
        whole()
    })
    .await;
    let folder = folder.get_or_init(|| world.folder.join("answers"));
    let client = world.client();
    let answer = client.ask(&question("a")).await.unwrap();
    assert_eq!(answer.text, "the code");
    assert_eq!(ledger(&client).spent(), COST);
    assert_eq!(log.lines(Level::ERROR).len(), 1);
    // The file with the other name is gone.
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);

    // Something is there and can't be read, so it isn't paid again.
    let again = client.ask(&question("a")).await;
    assert!(matches!(again, Err(ModelError::Refused { .. })));
    assert_eq!(world.server.requests().len(), 1);
}

/// It is there, so the error must not tell a person to write a new one.
#[tokio::test]
async fn a_ledger_that_cant_be_opened_is_not_a_missing_one() {
    let world = World::new("open", |_, _| whole()).await;
    let file = world.folder.join("spent.jsonl");
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    let error = Ledger::open(&world.folder, 0).err();
    assert!(matches!(error, Some(OpenError::Io { .. })), "{error:?}");
}

/// Some network drives have no locks. Nobody should look for another process then.
#[test]
fn a_ledger_that_cant_be_locked_is_not_in_use() {
    let error = not_locked(TryLockError::Error(io::Error::other("no locks here")));
    assert!(matches!(error, OpenError::Io { .. }), "{error:?}");
}

#[tokio::test]
async fn a_panic_elsewhere_stops_nobody() {
    let world = World::new("panic", |_, _| whole()).await;
    let client = world.client();
    let holder = std::thread::scope(|scope| {
        let holder = scope.spawn(|| {
            let _ledger = ledger(&client);
            panic!("while it holds the ledger");
        });
        holder.join()
    });
    assert!(holder.is_err());
    client.ask(&question("a")).await.unwrap();
    assert_eq!(ledger(&client).spent(), COST);
}

/// With a wrong path, a folder that is there looks like nothing was spent.
#[tokio::test]
async fn keeping_an_answer_makes_no_ledger_folder() {
    let world = World::new("folder", |_, _| whole()).await;
    let folder = world.folder.join("wrong");
    let settings = Settings {
        folder: folder.clone(),
        paid: None,
    };
    let client = Client::open(settings).unwrap();
    let usage = PRICE.usage(1, 1);
    let text = "the code".to_owned();
    let kept = client.keep(&question("a"), &Reply { text, usage });
    assert!(kept.is_err());
    assert!(!folder.exists());
}

#[tokio::test]
async fn an_asker_that_gives_up_is_in_the_log() {
    let (log, _guard) = Log::start();
    let world = World::new("given-up", |number, _| match number {
        1 => busy(529, "retry-after: 0\r\n"),
        2 => Act::Hold(vec![]),
        _ => whole(),
    })
    .await;
    let client = world.client();
    let asked = question("a");
    let mut ask = client.ask(&asked);
    tokio::select! {
        answer = &mut ask => panic!("nobody answered: {answer:?}"),
        () = world.server.got(2) => {}
    }
    assert!(log.lines(Level::INFO).is_empty());
    drop(ask);
    let lines = log.lines(Level::INFO);
    assert_eq!(lines.len(), 1);
    let cost = format!("cost_micro_dollars={} ", most(&asked));
    for words in ["given up", "requests=2 ", &cost] {
        assert!(lines[0].contains(words), "{words} is missing: {}", lines[0]);
    }
    // The line shows status and ID of the last request, and that one got no reply.
    for words in ["529", "req_1"] {
        assert!(!lines[0].contains(words), "{words} is left: {}", lines[0]);
    }

    // Nothing is left behind for each of them.
    client.ask(&question("b")).await.unwrap();
    assert!(lock(&client.turns).is_empty());
    assert!(!log.lines(Level::INFO)[1].contains("given up"));
}

/// It is paid, so it isn't thrown away.
#[tokio::test]
async fn an_answer_at_the_last_moment_still_comes() {
    let answer = unless(ready(()), ready("the code")).await;
    assert_eq!(answer, Some("the code"));
}

/// One who waited for it can still be there. The old failure isn't for whoever asks after it.
#[tokio::test]
async fn after_a_failure_the_next_one_asks_anew() {
    let cut_off = WHOLE.replace("end_turn", "max_tokens");
    let world = World::new("anew", move |number, _| match number {
        1 => send(200, "", &cut_off),
        _ => whole(),
    })
    .await;
    let client = world.client();
    let asked = question("a");
    let (mut first, mut second) = (client.ask(&asked), client.ask(&asked));
    let failure = tokio::select! {
        biased;
        answer = &mut first => answer,
        answer = &mut second => panic!("the first one asks: {answer:?}"),
    };
    assert_eq!(failure, Err(ModelError::CutOff));
    let (third, second) = tokio::join!(biased; client.ask(&asked), second);
    assert_eq!(second, Err(ModelError::CutOff));
    assert_eq!(third.unwrap().text, "the code");
    assert_eq!(world.server.requests().len(), 2);
}

/// Added up, such a number would start again at 0.
#[tokio::test]
async fn the_highest_numbers_stay_the_highest() {
    let most = u64::MAX;
    let usage = |price| Price {
        input: price,
        output: price,
    };
    assert_eq!(usage(most).usage(most, most).cost_micro_dollars, most);

    let reply = WHOLE.replace(":412,", &format!(":{most},"));
    let world = World::new("highest", move |number, _| match number {
        1 => whole(),
        _ => send(200, "", &reply),
    })
    .await;
    let client = world.client();
    client.ask(&question("a")).await.unwrap();
    let answer = client.ask(&question("b")).await.unwrap();
    assert_eq!(answer.usage.cost_micro_dollars, most);
    let after = client.ask(&question("c")).await;
    assert_eq!(after, Err(ModelError::CapReached));
    drop(client);
    let after = world.client().ask(&question("c")).await;
    assert_eq!(after, Err(ModelError::CapReached));
}

/// A line that is missing or there twice: with it, the amount would be another one.
#[test]
fn calls_count_without_a_gap() {
    let ledger = |before: u64, calls: &[u64]| {
        let mut lines = format!("{{\"spent_before_micro_dollars\":{before}}}\n");
        for call in calls {
            let hash = "0".repeat(64);
            lines += &format!(
                "{{\"call\":{call},\"reserved\":10,\"question\":\"{hash}\",\"prompt\":\"p\",\
                 \"prompt_version\":1,\"try_number\":1,\"model\":\"m\"}}\n"
            );
        }
        add_up(lines.as_bytes())
    };
    assert_eq!(ledger(7, &[1, 2, 3]), Ok((37, 3)));
    assert_eq!(ledger(7, &[2]), Err(OpenError::Damaged { line: 2 }));
    assert_eq!(ledger(7, &[1, 1]), Err(OpenError::Damaged { line: 3 }));
    assert_eq!(ledger(7, &[1, 3]), Err(OpenError::Damaged { line: 3 }));
    // The highest number stays the highest here too.
    assert_eq!(ledger(u64::MAX, &[1]), Ok((u64::MAX, 1)));
}

/// The first error of the HTTP library only says that a request to this address failed.
#[tokio::test]
async fn the_reason_says_what_broke() {
    let mut world = World::new("reason", |_, _| Act::Send(vec![])).await;
    let short = why(&world.client(), "a").await;
    assert!(short.contains("closed"), "{short}");

    // Its words are cut, and the key is hidden in them, like in those of the service.
    world.server.address += &format!("/{KEY}/{}", "x".repeat(200));
    let long = why(&world.client(), "a").await;
    assert!(long.contains("[hidden]") && !long.contains(KEY), "{long}");
    assert_eq!(long.chars().count(), 200);
}

/// Words of the service are also in the request ID, and that goes into the log and the ledger.
#[tokio::test]
async fn a_request_id_can_hold_the_key() {
    let (log, _guard) = Log::start();
    let world = World::new("id", |_, _| {
        let head = format!("HTTP/1.1 200 \r\nrequest-id: {KEY}\r\nconnection: close\r\n");
        let length = WHOLE.len();
        Act::Send(format!("{head}content-length: {length}\r\n\r\n{WHOLE}").into())
    })
    .await;
    let client = world.client();
    client.ask(&question("a")).await.unwrap();
    drop(client);
    let ledger = fs::read_to_string(world.folder.join("spent.jsonl")).unwrap();
    for text in [log.everything(), ledger] {
        assert!(text.contains("[hidden]") && !text.contains(KEY), "{text}");
    }
}
