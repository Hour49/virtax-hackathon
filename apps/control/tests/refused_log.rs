//! How much a hostile machine can make us write. A process of its own, for the same reason as `log.rs`.
#![allow(clippy::unwrap_used, clippy::panic, dead_code)]

#[path = "shell/stage.rs"]
mod stage;

use control::shell::log::log;
use stage::classroom;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing_subscriber::filter::LevelFilter;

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

/// A version can be refused as often as it likes, and nobody cuts the log. The doorman has the same rule.
#[test]
fn a_machine_that_is_refused_again_and_again_does_not_fill_the_log() {
    let room = classroom("pupil-1");
    let kept = Log::default();
    let writer = kept.clone();
    tracing::subscriber::with_default(log(LevelFilter::INFO, move || writer.clone()), || {
        for _ in 0..1000 {
            // Not an address of ours, and a small record of another wish.
            room.send(room.read("/v1/nothing"));
            room.send(room.read("/v1/extras/family-other/note"));
        }
    });
    let kept = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    assert!(kept.contains("OtherWish"), "the reason has to be there");
    let lines = kept.lines().count();
    // One for each of the two reasons. The clock stands still here.
    assert_eq!(lines, 2, "{} bytes", kept.len());
}
