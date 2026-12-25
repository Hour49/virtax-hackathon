//! What a try writes into the log when the AI gave no answer. A process of its own, because the log belongs to the
//! whole process.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "../rebuild/apply.rs"]
mod apply;
#[path = "../rebuild/outside.rs"]
mod outside;
#[path = "../rebuild/stage.rs"]
mod stage;

use outside::Broken;
use stage::{Stage, Story};
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::LevelFilter;
use yours_core::ports::model::ModelError;
use yours_core::ports::updates::TryOrder;
use yours_testkit::build::version;

/// What the service says about its trouble.
const WORDS: &str = "words of somebody else";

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

/// The lines in the log after this try. `None`: the AI gives an answer that fits.
fn logged(level: LevelFilter, number: u8, error: Option<&ModelError>) -> Vec<String> {
    let stage = Stage::new(&Story::does_not_fit());
    stage.breaks(Broken {
        answer: error.map(|error| error.clone().into()),
        ..Broken::default()
    });
    // Nobody knows the ID of what a try makes, so it names no version to a reader.
    let order = TryOrder {
        version: version("made-in-this-try"),
        ..stage.order(number)
    };
    let kept = Log::default();
    let writer = kept.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(level)
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let ends = tracing::subscriber::with_default(log, || stage.tries(&order));
    assert_eq!(ends.is_err(), error.is_some(), "{ends:?}");
    let kept = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    kept.lines().map(str::to_owned).collect()
}

/// The owner reads the same each time, so only the log says which of the three it was. One test, so that nothing else
/// runs in this process meanwhile.
#[test]
fn the_log_says_which_try_got_no_answer_and_of_which_kind() {
    let why = WORDS.to_owned();
    let errors = [
        ModelError::TimedOut,
        ModelError::NoText,
        ModelError::Lost { why },
    ];
    for number in 1..=3 {
        let always = logged(LevelFilter::INFO, number, None);
        let mut kinds = BTreeSet::new();
        for error in &errors {
            let mut lines = logged(LevelFilter::INFO, number, Some(error));
            lines.retain(|line| !always.contains(line));
            let what = format!("try {number}, {error:?}: {lines:?}");
            assert_eq!(lines.len(), 1, "one line more, {what}");
            for named in ["notes", &number.to_string()] {
                assert!(lines[0].contains(named), "without {named}, {what}");
            }
            kinds.extend(lines);
            let all = logged(LevelFilter::TRACE, number, Some(error)).join("\n");
            assert!(!all.contains(WORDS), "{all}");
        }
        assert_eq!(kinds.len(), 3, "nobody can tell them apart: {kinds:?}");
    }
}
