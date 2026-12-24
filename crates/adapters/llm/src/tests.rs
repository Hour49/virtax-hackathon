//! The client against a small server that plays the service: no key, no internet and no real time.

#[cfg(target_os = "linux")]
mod claude;
mod log;
mod server;
mod world;

use self::log::Log;
use self::server::{Act, Request, WHOLE, busy, error, http, send, whole};
use self::world::{BEFORE, COST, KEY, PLENTY, World, question, reserved, soon};
use crate::{Client, OpenError, Paid, Price, Settings, Way};
use std::cell::RefCell;
use std::fs;
use std::future::pending;
use std::path::Path;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpSocket};
use tokio::task::JoinSet;
use tracing::Level;
use yours_core::ids::Hash;
use yours_core::ports::model::{Model, ModelError, Question, Reply, Usage};
use yours_core::secret::Secret;
use yours_testkit::suite;

/// The first line of a ledger.
const FIRST: &str = "{\"spent_before_micro_dollars\":1000000}\n";
/// A question that reserved money.
const CALL: &str = concat!(
    r#"{"call":1,"reserved":5000,"#,
    r#""question":"3f2a6b1c0d9e8f7a6b5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b7c6d5e4f3a","#,
    r#""prompt":"życzenie","prompt_version":3,"try_number":1,"model":"a-model"}"#,
    "\n"
);
/// What it cost in the end.
const PAID: &str = concat!(
    r#"{"call":1,"cost":700,"input_tokens":100,"output_tokens":15,"request_id":"req_1"}"#,
    "\n"
);

/// The service says it when its own limit for the month is reached.
const NO_MONEY_LEFT: &str = concat!(
    r#"{"type":"error","error":{"type":"rate_limit_error","message":"No.","#,
    r#""details":{"error_code":"enforced_spend_limit_reached"}},"request_id":"req_1"}"#,
);

fn reply(text: &str) -> Reply {
    let usage = Usage {
        input_tokens: 412,
        output_tokens: 95,
        cost_micro_dollars: COST,
    };
    let text = text.to_owned();
    Reply { text, usage }
}

/// One value for each line. The order of the fields and the blanks between them don't count.
fn json_lines(text: &str) -> Vec<serde_json::Value> {
    let line =
        |line| serde_json::from_str(line).unwrap_or_else(|_| panic!("a broken line: {text}"));
    text.lines().map(line).collect()
}

fn json(file: &Path) -> Vec<serde_json::Value> {
    json_lines(&fs::read_to_string(file).unwrap())
}

fn kind(answer: &Result<Reply, ModelError>) -> &'static str {
    match answer {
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

/// Why nobody can ask now. Any other result is a mistake.
#[cfg(target_os = "linux")]
fn why_unavailable(answer: Result<Reply, ModelError>) -> String {
    let Err(ModelError::Unavailable { why }) = answer else {
        panic!("nobody should be able to ask: {answer:?}");
    };
    why
}

/// Why it was refused. Any other result is a mistake.
fn why(answer: Result<Reply, ModelError>) -> String {
    let Err(ModelError::Refused { why }) = answer else {
        panic!("this should be refused: {answer:?}");
    };
    why
}

#[tokio::test]
async fn the_suite_of_the_port() {
    let script = |_, request: &Request| match request.body.contains(r#""max_tokens":1,"#) {
        true => send(200, "", &WHOLE.replace("end_turn", "max_tokens")),
        false => whole(),
    };
    let worlds = RefCell::new(Vec::new());
    suite::model::run(async || {
        let (rich, poor) = (World::new(script).await, World::new(script).await);
        let setup = suite::model::Setup {
            model: Arc::new(rich.client()),
            question: question("a wish"),
            answer: "the code".to_owned(),
            too_long: Question {
                max_answer_tokens: 1,
                ..question("a wish")
            },
            without_money: Arc::new(poor.open(poor.settings(0)).unwrap()),
        };
        worlds.borrow_mut().extend([rich, poor]);
        setup
    })
    .await;
}

#[tokio::test]
async fn a_recorded_answer_needs_nothing() {
    let world = World::playing(vec![]).await;
    fs::remove_file(world.ledger()).unwrap();
    let client = world.reader();
    client.keep(&question("a"), &reply("the code")).unwrap();
    let mut free = reply("the code");
    free.usage.cost_micro_dollars = 0;
    assert_eq!(client.ask(&question("a")).await, Ok(free));

    // The error names the file that is missing. With it, there is an answer.
    let why = why(client.ask(&question("b")).await);
    let mut words = why.split(|c: char| !c.is_ascii_hexdigit());
    let name = words.find(|word| word.len() == 64);
    let by_hand = r#"{"text":"by hand","input_tokens":1,"output_tokens":1}"#;
    fs::write(world.answer(name.expect(&why)), by_hand).unwrap();
    let answer = client.ask(&question("b")).await.unwrap();
    assert_eq!(answer.text, "by hand");

    assert!(world.asked().is_empty());
    assert!(!world.ledger().exists());
}

#[tokio::test]
async fn the_request_on_the_wire() {
    let world = World::playing(vec![]).await;
    let asked = question("Rename \"Tasks\" to\nZadań");
    world.client().ask(&asked).await.unwrap();
    let requests = world.asked();
    let request = &requests[0];
    assert!(request.head.starts_with("POST /v1/messages HTTP/1.1\r\n"));
    let key = format!("Bearer {KEY}");
    assert_eq!(request.header("authorization"), Some(key.as_str()));
    assert_eq!(request.header("anthropic-version"), Some("2026-10-21"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    let body = concat!(
        r#"{"model":"a-model","max_tokens":100,"system":"Answer in the format.","#,
        r#""messages":[{"role":"user","content":"Rename \"Tasks\" to\nZadań"}]}"#
    );
    assert_eq!(request.body, body);
}

#[tokio::test]
async fn two_questions_never_share_an_answer() {
    let base = Question {
        model: "a".to_owned(),
        prompt: "a".to_owned(),
        prompt_version: 1,
        instructions: "a".to_owned(),
        input: "a".to_owned(),
        try_number: 1,
        max_answer_tokens: 1,
    };
    let same = || base.clone();
    #[rustfmt::skip]
    let mut questions = vec![
        same(),
        Question { prompt_version: 11, ..same() },
        Question { try_number: 11, ..same() },
        Question { max_answer_tokens: 11, ..same() },
    ];
    // In a row, or with a line break or quotes between them, two fields could look like two others.
    // The one with a blank must not be trimmed.
    for text in ["aa", "a1", "1a", "a\na", "a\r\na", "a\",\"a", "a "] {
        let text = || text.to_owned();
        #[rustfmt::skip]
        questions.extend([
            Question { model: text(), ..same() },
            Question { prompt: text(), ..same() },
            Question { instructions: text(), ..same() },
            Question { input: text(), ..same() },
        ]);
    }
    let world = World::playing(vec![]).await;
    let client = world.reader();
    for (number, question) in questions.iter().enumerate() {
        client.keep(question, &reply(&number.to_string())).unwrap();
    }
    for (number, question) in questions.iter().enumerate() {
        let answer = client.ask(question).await.unwrap();
        assert_eq!(answer.text, number.to_string(), "{question:?}");
    }
}

/// Answers that are kept in git must still be found after a change to the client.
#[tokio::test]
async fn recordings_stay_valid() {
    let text = concat!(
        r#"["anthropic 2026-10-21","wish-change",3,1,{"model":"a-model","max_tokens":100,"#,
        r#""system":"Answer in the format.","messages":[{"role":"user","#,
        r#""content":"Rename \"Tasks\" to\nZadań"}]}]"#
    );
    let name = "10e55deb4a8f0c43a00e18997833fd6edca6514fba5bfa07d1f09302a96dee5a";
    assert_eq!(Hash::of(text.as_bytes()).as_str(), name);
    let world = World::playing(vec![]).await;
    let by_hand =
        "{\n  \"text\": \"by hand\",\n  \"input_tokens\": 412,\n  \"output_tokens\": 95\n}\n";
    fs::create_dir_all(world.answer(name).parent().unwrap()).unwrap();
    fs::write(world.answer(name), by_hand).unwrap();
    let asked = question("Rename \"Tasks\" to\nZadań");
    let answer = world.reader().ask(&asked).await.unwrap();
    assert_eq!(answer.text, "by hand");
}

#[tokio::test]
async fn a_restart_keeps_answers_and_money() {
    let world = World::playing(vec![]).await;
    let first = world.client().ask(&question("a")).await.unwrap();
    assert_eq!(first, reply("the code"));
    let again = world.client().ask(&question("a")).await.unwrap();
    assert_eq!(again.text, "the code");
    assert_eq!(again.usage.cost_micro_dollars, 0);
    assert_eq!(world.asked().len(), 1);

    // People and other tools read these files. The question itself is in neither.
    let name = &world.answers()[0];
    let kept = r#"{"text":"the code","input_tokens":412,"output_tokens":95}"#;
    assert_eq!(json(&world.answer(name)), json_lines(kept));
    let ledger = [
        FIRST,
        &format!(r#"{{"call":1,"reserved":{},"#, reserved(&question("a"))),
        &format!(r#""question":"{name}","prompt":"wish-change","prompt_version":3,"#),
        r#""try_number":1,"model":"a-model"}"#,
        "\n",
        r#"{"call":1,"cost":3548,"input_tokens":412,"output_tokens":95,"request_id":"req_1"}"#,
    ];
    assert_eq!(json(&world.ledger()), json_lines(&ledger.concat()));

    // 1,235.8 micro-dollars. They are rounded up, or a small paid answer would look free.
    let odd = Question {
        model: "an-odd-model".to_owned(),
        ..question("b")
    };
    let answer = world.client().ask(&odd).await.unwrap();
    assert_eq!(answer.usage.cost_micro_dollars, 1_236);
    world.assert_spent(BEFORE + COST + 1_236, "two calls").await;
}

#[tokio::test]
async fn a_crash_during_a_call_counts_in_full() {
    let world = World::playing(vec![Act::Hold(vec![])]).await;
    let size = || fs::metadata(world.ledger()).unwrap().len();
    let before = size();
    // More bytes than letters: the bytes count.
    let asked = question("Zadania na święta 🎄");
    let client = world.client();
    let mut ask = client.ask(&asked);
    tokio::select! {
        answer = &mut ask => panic!("nobody answered: {answer:?}"),
        () = world.server.got(1) => {}
    }
    assert!(size() > before, "nothing is reserved on the disk");
    drop(ask);
    drop(client);
    let full = reserved(&asked);
    world.assert_spent(BEFORE + full, "after the crash").await;

    // The answer is lost, so the same question is asked and paid again.
    let answer = world.client().ask(&asked).await;
    assert_eq!(answer, Ok(reply("the code")));
    world.assert_spent(BEFORE + full + COST, "paid again").await;
}

#[tokio::test]
async fn a_cut_last_line_is_removed() {
    let world = World::playing(vec![]).await;
    // The lines before it, the line that is cut, and what is spent without that line and with it.
    let ledgers = [
        (FIRST.to_owned(), CALL, BEFORE, BEFORE + 5_000),
        ([FIRST, CALL].concat(), PAID, BEFORE + 5_000, BEFORE + 700),
    ];
    for (lines, last, without, with) in ledgers {
        for cut in 1..last.len() {
            // Only the line break is missing, so the line stays.
            let (spent, count) = match cut == last.len() - 1 {
                true => (with, 3),
                false => (without, 2),
            };
            let left = [lines.as_bytes(), &last.as_bytes()[..cut]].concat();
            fs::write(world.ledger(), left).unwrap();
            why(world.ask_with_room_after(spent).await);
            // It worked on: two new lines are there, and they don't hang on the last one.
            let ledger = fs::read_to_string(world.ledger()).unwrap();
            let new = ledger.strip_prefix(&lines).expect(&ledger);
            assert_eq!(json_lines(new).len(), count, "{cut} bytes of {last}");
            // Half a line at its longest, and the whole one.
            if cut >= last.len() - 2 {
                world.assert_spent(spent, "after one more restart").await;
            }
        }
    }
}

#[tokio::test]
async fn never_a_wrong_zero() {
    let world = World::playing(vec![]).await;
    fs::remove_file(world.ledger()).unwrap();
    let error = world.open(world.settings(PLENTY)).err();
    let path = world.ledger();
    assert_eq!(error, Some(OpenError::NoLedger { path }));
    assert!(!world.ledger().exists());

    // Started in the wrong folder. The error says where it looked, and what a person has to write.
    let settings = Settings {
        folder: "no-such-folder".into(),
        ..world.settings(PLENTY)
    };
    let error = world.open(settings).err().unwrap();
    let path = std::path::absolute("no-such-folder/spent.jsonl").unwrap();
    for text in [path.to_str().unwrap(), "{\"spent_before_micro_dollars\":0}"] {
        assert!(error.to_string().contains(text), "{error}");
    }
    assert!(!Path::new("no-such-folder").exists());

    let ledgers = [
        (1, vec![""]),
        (1, vec![FIRST.trim_end()]),
        (1, vec!["{\"spent_before_micro"]),
        (1, vec!["{}\n"]),
        (1, vec![CALL]),
        (2, vec![FIRST, "{\"call\":1,\"rese\n"]),
        (2, vec![FIRST, "{\"call\":1,\"rese\n", CALL, PAID]),
        (2, vec![FIRST, PAID]),
        (4, vec![FIRST, CALL, PAID, PAID]),
    ];
    for (line, content) in ledgers {
        let content = content.concat();
        fs::write(world.ledger(), &content).unwrap();
        let error = world.open(world.settings(PLENTY)).err();
        assert_eq!(error, Some(OpenError::Damaged { line }), "{content}");
        assert_eq!(fs::read_to_string(world.ledger()).unwrap(), content);
    }

    // The highest number there is. Adding the next call to it must not start again at 0.
    let most = FIRST.replace("1000000", &u64::MAX.to_string());
    fs::write(world.ledger(), most).unwrap();
    let answer = world.client().ask(&question("a")).await;
    assert_eq!(answer, Err(ModelError::CapReached));
}

#[tokio::test]
async fn a_damaged_answer_is_not_paid_again() {
    let world = World::playing(vec![]).await;
    let kept = world.client().keep(&question("a"), &reply("the code"));
    kept.unwrap();
    let name = &world.answers()[0];
    for damaged in ["", "{\"text\":\"the co", "{\"text\":\"the code\"}"] {
        fs::write(world.answer(name), damaged).unwrap();
        let why = why(world.client().ask(&question("a")).await);
        assert!(why.contains(name), "{why}");
        let left = fs::read_to_string(world.answer(name)).unwrap();
        assert_eq!(left, damaged);
    }
    assert!(world.asked().is_empty());
}

#[tokio::test]
async fn many_at_once_stay_under_the_cap() {
    // An answer costs all that was reserved, so no room comes back. Nobody gets one before three
    // requests are there, so they are under way at the same moment.
    let world = World::new(|_, request| {
        let input = format!(":{},", request.body.len() + 1_000);
        let body = WHOLE.replace(":412,", &input).replace(":95,", ":100,");
        Act::SendAfter(3, http(200, "", &body))
    })
    .await;
    let price = reserved(&question("0"));
    let cap = BEFORE + 4 * price - 1;
    let client = Arc::new(world.open(world.settings(cap)).unwrap());
    let mut asks = JoinSet::new();
    for number in 0..10 {
        let client = Arc::clone(&client);
        asks.spawn(async move { client.ask(&question(&number.to_string())).await });
    }
    soon(pending::<()>()).await;
    let begun = world.time.waits().len();
    assert!(begun >= 3, "one waits for the other");
    let answers = asks.join_all().await;
    let mut kinds: Vec<_> = answers.iter().map(kind).collect();
    kinds.sort_unstable();
    let expected = [vec!["answer"; 3], vec!["cap reached"; 7]].concat();
    assert_eq!(kinds, expected);
    assert_eq!(world.asked().len(), 3);

    // Kept answers still come, and cost nothing.
    let mut kept = 0;
    for number in 0..10 {
        if let Ok(answer) = client.ask(&question(&number.to_string())).await {
            assert_eq!(answer.usage.cost_micro_dollars, 0);
            kept += 1;
        }
    }
    assert_eq!((kept, world.asked().len()), (3, 3));
    drop(client);
    world.assert_spent(BEFORE + 3 * price, "three calls").await;
}

#[tokio::test]
async fn equal_questions_are_paid_once() {
    let cut_off = send(200, "", &WHOLE.replace("end_turn", "max_tokens"));
    for (act, result) in [(whole(), "answer"), (cut_off, "cut off")] {
        let world = World::playing(vec![act]).await;
        let client = world.client();
        let asked = question("a");
        let ask = || client.ask(&asked);
        let answers: [_; 3] = tokio::join!(ask(), ask(), ask()).into();
        assert_eq!(answers.each_ref().map(kind), [result; 3]);
        assert_eq!(world.asked().len(), 1);
        // Whoever adds up the costs of all answers gets what was paid.
        let costs = answers.iter().flatten();
        let costs: u64 = costs.map(|answer| answer.usage.cost_micro_dollars).sum();
        assert_eq!(costs, if result == "answer" { COST } else { 0 });
        drop(client);
        world.assert_spent(BEFORE + COST, result).await;
    }

    // The one who pays gives up. The one who waited doesn't wait for ever: it asks and pays.
    let world = World::playing(vec![Act::Hold(vec![])]).await;
    let client = world.client();
    let asked = question("a");
    let (mut first, mut second) = (client.ask(&asked), client.ask(&asked));
    tokio::select! {
        biased;
        answer = &mut first => panic!("nobody answered: {answer:?}"),
        answer = &mut second => panic!("nobody answered: {answer:?}"),
        () = world.server.got(1) => {}
    }
    drop(first);
    let early = soon(&mut second).await;
    assert_eq!(world.time.waits().len(), 2, "nobody asks any more");
    let answer = match early {
        Some(answer) => answer,
        None => second.await,
    };
    assert_eq!(answer, Ok(reply("the code")));
    assert_eq!(world.asked().len(), 2);
}

#[tokio::test]
async fn only_busy_is_repeated() {
    let later = |status, seconds| busy(status, &format!("retry-after: {seconds}\r\n"));
    let redirect = send(307, "location: /v1/messages\r\n", "");
    let mut cases = vec![
        (vec![busy(429, ""); 4], "busy", vec![5, 20]),
        (vec![busy(503, ""); 4], "busy", vec![5, 20]),
        (vec![busy(529, ""); 4], "busy", vec![5, 20]),
        (vec![busy(529, "")], "answer", vec![5]),
        (vec![later(429, 7), later(503, 60)], "answer", vec![7, 60]),
        (vec![later(429, 61)], "busy", vec![]),
        (vec![busy(503, ""), later(529, 3600)], "busy", vec![5]),
        (vec![redirect], "refused", vec![]),
        (vec![Act::Send(vec![])], "lost", vec![]),
    ];
    for status in [400, 401, 402, 403, 404, 413, 500, 502, 504] {
        let act = error(status, "some_error", "No.");
        let result = match status {
            401 => "unavailable",
            400..500 => "refused",
            _ => "lost",
        };
        cases.push((vec![act], result, vec![]));
    }
    for (number, (acts, result, pauses)) in cases.into_iter().enumerate() {
        let world = World::playing(acts).await;
        let answer = world.client().ask(&question("a")).await;
        assert_eq!(kind(&answer), result, "case {number}: {answer:?}");
        let requests = world.asked().len();
        assert_eq!(requests, pauses.len() + 1, "case {number}");
        // One limit of 10 minutes over all of it.
        let waits = [vec![600], pauses].concat();
        assert_eq!(world.time.waits(), waits, "case {number}");
    }
}

#[tokio::test]
async fn a_call_ends_at_its_limit() {
    let whole = http(200, "", WHOLE);
    let half = whole[..whole.len() / 2].to_vec();
    // What the service does, and how many waits have begun by then: the limit, and one pause.
    let cases = [
        ("no answer", Act::Hold(vec![]), 1),
        ("half an answer", Act::Hold(half), 1),
        ("a pause", busy(529, ""), 2),
    ];
    for (name, act, waits) in cases {
        let world = World::playing(vec![act]).await.holding_every_wait();
        let client = world.client();
        let asked = question("a");
        let mut ask = client.ask(&asked);
        let begun = async {
            world.server.got(1).await;
            assert!(!world.time.waits().is_empty(), "{name}: there is no limit");
            world.time.began(waits).await;
        };
        tokio::select! {
            answer = &mut ask => panic!("{name}: {answer:?}"),
            () = begun => {}
        }
        assert_eq!(soon(&mut ask).await, None, "{name}");
        world.time.reach_the_limit();
        let answer = soon(&mut ask).await;
        assert_eq!(answer, Some(Err(ModelError::TimedOut)), "{name}");
        drop(ask);
        drop(client);
        // In the pause no answer can have been paid, so there both amounts are fine.
        if waits == 1 {
            world.assert_spent(BEFORE + reserved(&asked), name).await;
        }
    }
}

/// What comes back, the result, and what counts as spent.
#[rustfmt::skip]
fn replies() -> Vec<(&'static str, Vec<Act>, &'static str, u64)> {
    let full = reserved(&question("a"));
    let with = |old: &str, new: &str| {
        assert!(WHOLE.contains(old), "{old}");
        vec![send(200, "", &WHOLE.replace(old, new))]
    };
    let ends = |reason: &str| with("end_turn", reason);
    let text = r#"{"type":"text","text":"the code"}"#;
    let mut all = vec![
        ("a whole answer", vec![whole()], "answer", COST),
        ("a text in two parts", with(text, r#"{"type":"text","text":"the "},{"type":"text","text":"code"}"#), "answer", COST),
        ("dearer than reserved", with(":95,", ":5000,"), "answer", 412 * 4 + 5_000 * 20),
        ("our limit of tokens", ends("max_tokens"), "cut off", COST),
        ("the model's limit", ends("model_context_window_exceeded"), "cut off", COST),
        ("a refusal", ends("refusal"), "no text", COST),
        ("another reason to stop", ends("pause_turn"), "lost", COST),
        ("no text", with(&format!(",{text}"), ""), "no text", COST),
        ("an empty text", with("the code", ""), "no text", COST),
        ("broken JSON", vec![send(200, "", &WHOLE[..WHOLE.len() - 1])], "lost", full),
        ("no usage", with("usage", "used"), "lost", full),
        ("a text for 0 tokens of input", with(":412,", ":0,"), "lost", full),
        ("a text of 0 tokens", with(":95,", ":0,"), "lost", full),
        ("a refusal before any text", vec![send(200, "", &WHOLE.replace("end_turn", "refusal").replace(&format!(",{text}"), "").replace(":95,", ":0,"))], "no text", 412 * 4),
        ("too much", vec![Act::Flood], "lost", full),
        ("busy at first", vec![busy(429, "")], "answer", COST),
        ("lost after busy", vec![busy(429, ""), Act::Send(vec![])], "lost", full),
        ("no money left at the service", vec![send(429, "", NO_MONEY_LEFT)], "unavailable", 0),
        ("the key is not valid", vec![error(401, "authentication_error", "No.")], "unavailable", 0),
        ("a redirect", vec![send(307, "location: /v1/messages\r\n", "")], "refused", 0),
        ("closed without an answer", vec![Act::Send(vec![])], "lost", full),
        ("half a first line", vec![Act::Send(b"HTTP/1.1 2".to_vec())], "lost", full),
        ("half an answer", vec![Act::Send(http(200, "", WHOLE)[..300].to_vec())], "lost", full),
    ];
    let errors = |status, count| vec![error(status, "some_error", "No."); count];
    all.extend([429, 503, 529].map(|status| ("busy", errors(status, 3), "busy", 0)));
    all.extend([400, 402, 403, 404, 413, 418].map(|status| ("our mistake", errors(status, 1), "refused", 0)));
    all.extend([500, 502, 504, 599].map(|status| ("its mistake", errors(status, 1), "lost", full)));
    all
}

#[tokio::test]
async fn each_reply_has_its_result_and_its_cost() {
    for (name, acts, result, counted) in replies() {
        let world = World::playing(acts).await;
        let client = world.client();
        let answer = client.ask(&question("a")).await;
        assert_eq!(kind(&answer), result, "{name}: {answer:?}");
        // After one of these three, the same question comes again later, and as often as it takes.
        let waits = ["busy", "unavailable", "refused"].contains(&result);
        assert_eq!(waits, counted == 0, "{name}: it would be paid each time");
        assert!(!world.server.is_drained(), "{name}: it reads for ever");
        // A failure isn't kept: the same question asks again and gets its answer.
        let again = client.ask(&question("a")).await.unwrap();
        assert_eq!(again.text, "the code", "{name}");
        let paid_again = if answer.is_ok() { 0 } else { COST };
        assert_eq!(again.usage.cost_micro_dollars, paid_again, "{name}");
        drop(client);
        world
            .assert_spent(BEFORE + counted + paid_again, name)
            .await;
    }
}

#[tokio::test]
async fn no_connection_costs_nothing() {
    // Nobody listens at the first address, and nobody speaks TLS at the second.
    let world = World::playing(vec![]).await;
    let deaf = TcpSocket::new_v4().unwrap();
    deaf.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let hangs_up = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addresses = [
        format!("http://{}", deaf.local_addr().unwrap()),
        format!("https://{}", hangs_up.local_addr().unwrap()),
    ];
    tokio::spawn(async move { while hangs_up.accept().await.is_ok() {} });
    for address in addresses {
        let settings = world.settings(PLENTY);
        let client = Client::open_with(settings, &address, world.time.clone());
        why(client.unwrap().ask(&question("a")).await);
        world.assert_spent(BEFORE, &address).await;
    }
}

/// The owner reads it, so it has to help. It must not fill the page.
#[tokio::test]
async fn a_reason_helps_and_stays_short() {
    let long = "x".repeat(5_000);
    let too_low = format!("Your credit balance is too low.\u{1b}[2J\n{long}");
    #[rustfmt::skip]
    let cases = [
        (error(402, "billing_error", &too_low), ["402", "billing_error", "req_1", "balance is too low"]),
        (error(500, "api_error", &too_low), ["500", "api_error", "req_1", "balance is too low"]),
        (send(429, "", NO_MONEY_LEFT), ["429", "rate_limit_error", "req_1", "enforced_spend_limit_reached"]),
    ];
    for (act, words) in cases {
        let world = World::playing(vec![act]).await;
        let answer = world.client().ask(&question("a")).await;
        let Err(
            ModelError::Refused { why }
            | ModelError::Unavailable { why }
            | ModelError::Lost { why },
        ) = answer
        else {
            panic!("{answer:?}");
        };
        for word in words {
            assert!(why.contains(word), "{word} is missing: {why}");
        }
        assert!(!why.contains(char::is_control), "{why:?}");
        assert!(why.matches('x').count() <= 200, "{why}");
    }
}

#[tokio::test]
async fn the_key_stays_hidden() {
    let (log, _guard) = Log::start();
    // The service repeats the key, also where a long message is cut.
    let mut acts = vec![send(500, "", &format!("<p>{KEY}</p>"))];
    for before in (0..=200).step_by(20) {
        let message = format!("{}{KEY}", "x".repeat(before));
        acts.push(error(401, "authentication_error", &message));
    }
    let failures = acts.len();
    let world = World::playing(acts).await;
    let client = world.client();
    let mut seen = format!("{:?}", world.settings(PLENTY));
    for number in 0..failures {
        let error = client.ask(&question(&number.to_string())).await;
        let error = error.unwrap_err().to_string();
        assert!(number != 1 || error.contains("[hidden]"), "{error}");
        seen += &error;
    }
    client.ask(&question("a")).await.unwrap();
    drop(client);
    seen += &log.everything();
    seen += &fs::read_to_string(world.ledger()).unwrap();
    for name in world.answers() {
        seen += &fs::read_to_string(world.answer(&name)).unwrap();
    }
    assert!(!seen.contains("the-key"), "{seen}");
}

#[tokio::test]
async fn the_log_has_the_call_but_not_its_words() {
    let (log, _guard) = Log::start();
    let failed = error(400, "invalid_request_error", "private message");
    let lost = error(500, "api_error", "private too");
    let world = World::playing(vec![busy(529, ""), whole(), failed, lost]).await;
    let client = world.client();
    let asked = Question {
        prompt_version: 37,
        try_number: 4,
        instructions: "private instructions".to_owned(),
        ..question("private wish")
    };
    client.ask(&asked).await.unwrap();
    client.ask(&asked).await.unwrap();
    why(client.ask(&question("private too")).await);
    let last = question("private again");
    client.ask(&last).await.unwrap_err();

    // One line for each question at its end, and one for the repeat.
    let lines = log.lines(Level::INFO);
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(log.lines(Level::WARN).len(), 1);
    let name = &world.answers()[0][..12];
    let spent = (BEFORE + COST).to_string();
    let full = reserved(&last).to_string();
    #[rustfmt::skip]
    let expected: [(&str, &[&str]); 4] = [
        (&lines[0], &[name, "wish-change", "37", "4", "a-model", "answer", "2", "200", "req_1", "412", "95", "3548", &spent]),
        (&lines[1], &[name, "wish-change", "37", "4", "a-model", "answer", "0"]),
        (&lines[2], &["wish-change", "3", "1", "a-model", "refused", "400", "req_1", "0", &spent]),
        (&lines[3], &["wish-change", "3", "1", "a-model", "lost", "500", "req_1", &full]),
    ];
    for (line, words) in expected {
        let part_of_word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
        let found: Vec<_> = line.split(|c| !part_of_word(c)).collect();
        for word in words {
            assert!(found.contains(word), "{word} is missing: {line}");
        }
    }
    let everything = log.everything();
    for word in ["private", "the code", KEY] {
        assert!(!everything.contains(word), "{word}: {everything}");
    }
}

#[tokio::test]
async fn one_process_spends() {
    let world = World::playing(vec![]).await;
    let first = world.client();
    first.ask(&question("a")).await.unwrap();
    let second = world.open(world.settings(PLENTY)).err();
    assert_eq!(second, Some(OpenError::InUse));
    let kept = world.reader().ask(&question("a")).await.unwrap();
    assert_eq!(kept.text, "the code");
    drop(first);
    world.assert_spent(BEFORE + COST, "the first is gone").await;
}

#[tokio::test]
async fn bad_settings_are_refused() {
    let world = World::playing(vec![]).await;
    let open = |change: &dyn Fn(&mut Paid)| {
        let mut settings = world.settings(PLENTY);
        change(settings.paid.as_mut().unwrap());
        world.open(settings).err()
    };
    let with_price = |input, output| {
        open(&|paid| {
            let price = Price { input, output };
            paid.prices.insert("a-model".to_owned(), price);
        })
    };
    let model = "a-model".to_owned();
    let too_low = Some(OpenError::Price { model });
    assert_eq!(with_price(0, 20_000_000), too_low);
    assert_eq!(with_price(4, 20), too_low);
    assert_eq!(with_price(4_000_000, 999), too_low);
    // $4 and $20 as thousandths of a dollar, or for a thousand tokens.
    assert_eq!(with_price(4_000, 20_000), too_low);
    assert_eq!(with_price(99_999, 100_000), too_low);
    assert_eq!(with_price(100_000, 100_000), None);
    // Input and output are swapped.
    assert_eq!(with_price(20_000_000, 4_000_000), too_low);

    // The service gets the last two without the blank, and we would look for them with it.
    for key in [
        "",
        "the-key\n",
        "the-key\r\nx-more: 1",
        "the-key ",
        "the-key\t",
    ] {
        let error = open(&|paid| paid.way = Way::Key(Secret::new(key.to_owned()))).unwrap();
        assert_eq!(error, OpenError::Key);
        assert!(!format!("{error} {error:?}").contains("the-key"));
    }

    // Nobody knows what this one costs.
    let unknown = Question {
        model: "unknown".to_owned(),
        ..question("a")
    };
    why(world.client().ask(&unknown).await);
    assert!(world.asked().is_empty());
}
