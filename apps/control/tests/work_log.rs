//! What background work leaves in the log. A process of its own, for the reason given in `log.rs`.
#![allow(clippy::unwrap_used, clippy::panic)]

use control::shell::settings::Restarts;
use control::shell::work::{Background, Stop, Work, WorkError};
use std::io::{self, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use yours_core::Answer;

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

/// Fails, and every second time it panics.
#[derive(Default)]
struct Broken(AtomicU32);

impl Work for Broken {
    fn name(&self) -> &'static str {
        "cleaning"
    }

    fn run<'a>(&'a self, _: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async {
            if self.0.fetch_add(1, Ordering::SeqCst) % 2 == 1 {
                panic!("the text of a pupil");
            }
            let why = "the ledger is away".to_owned();
            Err(WorkError { why })
        })
    }
}

#[tokio::test(start_paused = true)]
async fn work_that_is_given_up_is_named_once_with_its_reason() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _here = tracing::subscriber::set_default(subscriber);
    let restarts = Restarts {
        most: 2,
        within: Duration::from_secs(60),
    };
    let background = Background::start(vec![Arc::new(Broken::default())], restarts);
    tokio::time::sleep(Duration::from_secs(100)).await;
    background.stop(Duration::from_secs(1)).await;

    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let errors: Vec<_> = log.lines().filter(|line| line.contains("ERROR")).collect();
    assert_eq!(errors.len(), 1, "{log}");
    for part in ["given up", "cleaning", "the ledger is away"] {
        assert!(errors[0].contains(part), "{log}");
    }
    assert_eq!(log.matches("will restart").count(), 2, "{log}");
    assert!(!log.contains("pupil"), "{log}");
}
