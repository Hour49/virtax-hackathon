//! What never gets into the log, also when everything is asked for. A process of its own, for the
//! same reason as `log.rs`.
#![allow(clippy::unwrap_used)]

use control::shell::log::log;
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

/// `html5ever` writes down each word of a page that it reads.
#[test]
fn the_words_of_a_page_never_reach_the_log() {
    let kept = Log::default();
    let writer = kept.clone();
    let everything = log(LevelFilter::TRACE, move || writer.clone());
    tracing::subscriber::with_default(everything, || {
        tracing::error!(target: "html5ever", "private");
        tracing::debug!(target: "html5ever::tokenizer", "private");
        tracing::warn!(target: "markup5ever::interface", "private");
        tracing::trace!(target: "scraper::html", "private");
        tracing::debug!(target: "selectors::matching", "private");
        // Ours, and a name that only begins like one of theirs.
        tracing::trace!("our own line");
        tracing::debug!(target: "scrapers", "another line");
    });
    let kept = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    assert!(!kept.contains("private"), "{kept}");
    assert!(
        kept.contains("our own line") && kept.contains("another line"),
        "{kept}"
    );
}
