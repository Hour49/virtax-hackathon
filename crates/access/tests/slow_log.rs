//! What the log says about a read that was given up. A process of its own: `tracing` decides for the whole
//! process which log lines are wanted.
#![allow(clippy::unwrap_used, clippy::panic)]
#[path = "support/held.rs"]
mod held;
mod support;

use held::Held;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use support::*;
use yours_access::{Access, Error};

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The number behind this name in a line of the log.
fn number(line: &str, name: &str) -> u64 {
    let Some((_, rest)) = line.split_once(&format!("{name}=")) else {
        panic!("no {name} in {line}");
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap()
}

/// What stands still, and what the store says about it, if it does.
#[derive(Clone, Copy)]
enum Slow {
    Ledger,
    Store(Option<&'static str>),
}

/// The whole log of one read that is given up.
fn log_of(rig: &Rig, slow: Slow) -> String {
    let ledger = Held::new(&rig.ledger, matches!(slow, Slow::Ledger));
    let live = match slow {
        Slow::Ledger => Held::new(&rig.live, false),
        Slow::Store(None) => Held::new(&rig.live, true),
        Slow::Store(Some(says)) => Held::that_says(&rig.live, says),
    };
    let (clock, pages) = (rig.clock.clone(), rig.pages.clone());
    let access = Access::new(key(), clock, ledger, live, pages);
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, || {
        let is_up = Arc::new(AtomicBool::new(false));
        let asks = is_up.clone();
        let time = std::future::poll_fn(move |_| match asks.load(Ordering::SeqCst) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        });
        let wire = rig.wire.as_ref();
        let mut read = access.execute_within(&rig.caller, wire, &rig.op, Box::pin(time));
        let mut context = Context::from_waker(Waker::noop());
        // The read comes as far as it can, and then its time is up.
        assert_eq!(read.as_mut().poll(&mut context), Poll::Pending);
        is_up.store(true, Ordering::SeqCst);
        let given_up = Poll::Ready(Err(Error::TookTooLong));
        assert_eq!(read.as_mut().poll(&mut context), given_up);
    });
    let log = log.0.lock().unwrap().clone();
    String::from_utf8(log).unwrap()
}

#[test]
fn one_line_says_what_a_read_waited_for_and_how_long() {
    for (slow, expected) in [
        (Slow::Ledger, "ledger"),
        (Slow::Store(None), "database"),
        (Slow::Store(Some("connection")), "connection"),
        (Slow::Store(Some("statement")), "statement"),
    ] {
        let rig = Rig::current();
        let log = log_of(&rig, slow);
        let lines: Vec<_> = log.lines().collect();
        let [line] = lines[..] else {
            panic!("not one line: {log}");
        };
        assert!(line.contains("data took too long"), "{line}");
        let says = line.contains(&format!("waits_for=\"{expected}\""));
        assert!(
            says || line.contains(&format!("waits_for={expected}")),
            "{expected}: {line}"
        );
        assert!(line.contains(rig.caller.as_str()), "{line}");
        // Nobody waited here, so both are small. What counts is that they are there.
        assert!(number(line, "ledger_ms") < 60_000 && number(line, "database_ms") < 60_000);
        for hidden in [
            rig.wire.as_ref().unwrap().expose().as_str(),
            std::str::from_utf8(key().expose()).unwrap(),
            rig.pass.person.as_str(),
        ] {
            assert!(!line.contains(hidden), "{line}");
        }
    }
}
