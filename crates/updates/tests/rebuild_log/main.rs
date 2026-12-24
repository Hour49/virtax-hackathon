//! What a try writes into the log when a build does not make its files again. A process of its own, because the log
//! belongs to the whole process.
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
#[path = "../rebuild/wrong.rs"]
mod wrong;

use stage::{Stage, Story};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::LevelFilter;
use wrong::{WRONG, on_the_old_side};
use yours_core::formats::change::FilePath;
use yours_core::ports::updates::TryOrder;
use yours_core::version::Build;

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

/// What the log has after this try.
fn logged(level: LevelFilter, stage: &Stage, order: &TryOrder) -> String {
    let kept = Log::default();
    let writer = kept.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(level)
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    drop(tracing::subscriber::with_default(log, || {
        stage.tries(order)
    }));
    String::from_utf8(kept.0.lock().unwrap().clone()).unwrap()
}

/// The builds of the order that can be wrong: three on the old side, and two on the new one.
fn one_of(order: &mut TryOrder, place: usize) -> &mut Build {
    match place {
        0..3 => on_the_old_side(order, place),
        _ => &mut order.parent.made_of.builds[place - 3],
    }
}

fn a_try(place: usize, breaks: fn(&mut Build) -> FilePath) -> (Stage, TryOrder, [String; 3]) {
    let stage = Stage::new(&Story::fits().on_two_wishes());
    let mut order = stage.order(1);
    let build = one_of(&mut order, place);
    let file = breaks(build).to_string();
    let names = [stage.old.id.to_string(), build.hash.0.to_string(), file];
    (stage, order, names)
}

/// The reason of the try is one fixed sentence, so only the log says which build it was. Whoever reads it may not see
/// the code of everybody. One test, so that nothing else runs in this process meanwhile.
#[test]
fn the_log_names_the_version_the_build_and_the_file_and_no_line_of_code() {
    for (what, breaks) in WRONG {
        for place in 0..5 {
            let (stage, order, names) = a_try(place, breaks);
            let log = logged(LevelFilter::INFO, &stage, &order);
            let has_all = |line: &str| names.iter().all(|name| line.contains(name));
            assert!(
                log.lines().any(has_all),
                "{what}, {place}: {names:?}\n{log}"
            );

            let (stage, order, _) = a_try(place, breaks);
            let log = logged(LevelFilter::TRACE, &stage, &order);
            assert!(!log.contains("secret"), "{what}, {place}: {log}");
        }
    }
}
