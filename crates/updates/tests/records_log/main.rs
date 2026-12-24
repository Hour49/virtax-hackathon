//! What the search for somebody's records writes into the log. A process of its own, because the log
//! belongs to the whole process.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../records/stage.rs"]
mod stage;

use stage::{App, PERSON, Stage, asks, no_answer, page};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::LevelFilter;
use yours_core::version::Verdict;
use yours_testkit::live::{LiveCall, LiveFault};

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

const KEYS: [&str; 3] = ["ana-is-ill", "ana-moves-away", "ana-gets-help"];

/// What the log has after one search, and how the search ended.
fn logged(level: LevelFilter, stage: &Stage) -> (Vec<String>, String) {
    let kept = Log::default();
    let writer = kept.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(level)
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let ended = tracing::subscriber::with_default(log, || stage.are_found());
    let kept = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    (
        kept.lines().map(str::to_owned).collect(),
        format!("{ended:?}"),
    )
}

/// One test, so that nothing else runs in this process meanwhile.
#[test]
fn the_log_counts_records_that_nobody_sees_and_names_nobody() {
    let stage = Stage::new(&KEYS, &KEYS, asks(&[]), asks(&[]));
    let (lines, _) = logged(LevelFilter::INFO, &stage);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains('3'), "how many records: {lines:?}");

    let stage = Stage::new(&KEYS, &KEYS, asks(&KEYS), asks(&KEYS));
    assert_eq!(stage.are_found(), Ok(Verdict::Passed));
    let (lines, _) = logged(LevelFilter::INFO, &stage);
    assert_eq!(lines, Vec::<String>::new(), "nothing special happened");

    let silent = || App::new([("/", page(&KEYS[..1], &["/x"])), ("/x", Err(no_answer()))]);
    let not_there = Stage::new(&KEYS, &KEYS, asks(&KEYS), asks(&KEYS)).without_the_new_store();
    let stages = [
        Stage::new(&KEYS, &KEYS, asks(&[]), asks(&[])),
        Stage::new(&KEYS, &KEYS, asks(&KEYS), asks(&[])),
        Stage::new(&KEYS, &KEYS, asks(&KEYS), silent()),
        Stage::new(&KEYS, &KEYS, silent(), asks(&KEYS)),
        Stage::new(&KEYS, &KEYS[..1], asks(&KEYS), asks(&KEYS)),
        not_there,
    ];
    let failing = Stage::new(&KEYS, &KEYS, asks(&KEYS), asks(&KEYS));
    failing.live.faults.next(LiveCall::Record, LiveFault::Lost);
    for stage in stages.iter().chain([&failing]) {
        let (lines, ended) = logged(LevelFilter::TRACE, stage);
        let all = lines.join("\n") + &ended;
        for private in ["ana-", "A link", PERSON] {
            assert!(!all.contains(private), "{private}: {all}");
        }
    }
}
