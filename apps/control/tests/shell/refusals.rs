//! The data listener: one refusal for everything, and nothing is read for somebody without the key.

use crate::serve::{APP, LIMITS, program};
use crate::stage::{DOORMAN, Named, Street, classroom, door, get, soon, status};
use control::shell::data::{DataEndpoint, KEY_HEADER, MACHINE_HEADER};
use control::shell::serve::{CutOff, Entrance, MOST_BYTES, Shell};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;
use yours_access::Access;
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::time::Time;
use yours_testkit::ledger::FakeLedger;

/// The head of a save with this key. `Connection: close` as in `get`, because it comes back.
fn head(key: &str, pass: &str, headers: &str) -> Vec<u8> {
    format!(
        "POST /v1/messages HTTP/1.1\r\nHost: 127.0.0.1:8081\r\nConnection: close\r\n\
         {KEY_HEADER}: {key}\r\n\
         {MACHINE_HEADER}: machine-1\r\nx-app-pass: {pass}\r\n{headers}\r\n"
    )
    .into_bytes()
}

/// Every byte of the answer except its time.
fn refusal(answer: &str) -> String {
    assert_eq!(status(answer), "403", "{answer}");
    assert!(
        answer.ends_with("\r\n\r\n{\"error\":\"refused\"}"),
        "{answer}"
    );
    let lines = answer.split("\r\n");
    let kept: Vec<_> = lines.filter(|line| !line.starts_with("date: ")).collect();
    kept.join("\r\n")
}

/// What somebody without the key hears. All the others have to be the same.
async fn plain(data: &Street) -> String {
    refusal(&data.ask(&get(APP)).await)
}

const CHUNKED: &str = "Transfer-Encoding: chunked\r\n";

#[tokio::test(start_paused = true)]
async fn a_body_that_does_not_come_whole_gets_the_same_refusal() {
    let program = program(Named::new("app"), vec![]);
    let data = &program.data;
    let plain = plain(data).await;
    let with_key = |headers: &str| head(DOORMAN, &program.room.pass, headers);

    let long = format!("Content-Length: {}\r\n", MOST_BYTES + 1);
    assert_eq!(
        refusal(&data.ask(&with_key(&long)).await),
        plain,
        "too large"
    );

    let (endless, sent) = data.ask_without_end(&with_key(CHUNKED)).await;
    assert_eq!(refusal(&endless), plain, "without an end");
    assert!(sent < 2 * MOST_BYTES, "{sent}");

    let started = Instant::now();
    let slow = data.ask_slowly(&with_key("Content-Length: 1000\r\n")).await;
    assert_eq!(refusal(&slow), plain, "too slow");
    assert_eq!(started.elapsed(), LIMITS.request_time);

    for (what, body) in [
        ("no chunk", "no chunk\r\n"),
        ("a trailer", "2\r\n{}\r\n0\r\nx-app-step: 1\r\n\r\n"),
    ] {
        let ask = [with_key(CHUNKED), body.into()].concat();
        assert_eq!(refusal(&data.ask(&ask).await), plain, "{what}");
    }
}

/// Whoever hasn't the key costs us nothing: the answer is there before the body.
#[tokio::test(start_paused = true)]
async fn without_the_key_the_body_is_not_read() {
    let program = program(Named::new("app"), vec![]);
    let plain = plain(&program.data).await;
    let started = Instant::now();
    let wrong = |headers: &str| head("wrong", &program.room.pass, headers);

    let (answer, sent) = program.data.ask_without_end(&wrong(CHUNKED)).await;
    assert_eq!(refusal(&answer), plain);
    // Only what fits between the two sides.
    assert!(sent < MOST_BYTES / 4, "{sent}");

    let slow = wrong("Content-Length: 1000\r\n");
    assert_eq!(refusal(&program.data.ask_slowly(&slow).await), plain);
    assert_eq!(started.elapsed(), Duration::ZERO);
}

struct BrokenClock;

impl Clock for BrokenClock {
    fn now(&self) -> Time {
        panic!("planned")
    }
}

#[tokio::test(start_paused = true)]
async fn a_data_request_that_panics_gets_the_same_refusal() {
    let room = classroom("pupil-1");
    let access = Access::new(
        Secret::new([3; 32]),
        Arc::new(BrokenClock),
        Arc::new(FakeLedger::default()),
        room.live.clone(),
        vec![],
    );
    let endpoint = DataEndpoint::new(Secret::new(DOORMAN.into()), Arc::new(access), None);
    let (_public, public_door) = door();
    let (data, data_door) = door();
    let public = Entrance {
        door: public_door,
        site: Named::new("public"),
    };
    let private = Entrance {
        door: data_door,
        site: Arc::new(endpoint),
    };
    let shell = Shell::start(public, private, vec![], LIMITS);
    let read = format!(
        "GET /v1/me HTTP/1.1\r\nHost: 127.0.0.1:8081\r\nConnection: close\r\n\
         {KEY_HEADER}: {DOORMAN}\r\n{MACHINE_HEADER}: machine-1\r\nx-app-pass: {}\r\n\r\n",
        room.pass
    );
    let answer = data.ask(read.as_bytes()).await;
    assert_eq!(refusal(&answer), plain(&data).await);
    assert_eq!(soon(shell.stop()).await, CutOff::default());
}
