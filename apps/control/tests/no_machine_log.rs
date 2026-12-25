//! What the log says when a page gets "The app is starting", or fails before a machine is asked. A process of its own, for the same reason as `log.rs`.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    dead_code,
    unused_imports
)]

#[path = "router/stage.rs"]
mod stage;
#[path = "router/watch.rs"]
mod watch;
/// The stage wants it. `tests/router` has the real one.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

use control::router::{OurPage, Show};
use control::shell::log::log;
use stage::{ANA, Stage, Tab, hello, play};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing_subscriber::filter::LevelFilter;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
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

/// The lines that this writes.
fn lines(test: impl Future<Output = ()>) -> Vec<String> {
    let kept = Log::default();
    let writer = kept.clone();
    let subscriber = log(LevelFilter::INFO, move || writer.clone());
    tracing::subscriber::with_default(subscriber, || play(test));
    let kept = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    kept.lines().map(str::to_owned).collect()
}

/// This page does not get a machine, because of this.
async fn fails(stage: &Stage, tab: &Tab, fault: FleetFault) {
    stage.fleet.faults.next(FleetCall::Lease, fault);
    let answer = tab.get("/").await;
    assert_eq!(stage.ours(&answer), OurPage::Starting { typed: None });
}

#[test]
fn the_log_says_why_there_was_no_machine_and_nothing_of_the_page() {
    let lines = lines(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        fails(&stage, &tab, FleetFault::StillStarting).await;
        stage.fleet.faults.next(FleetCall::Lease, FleetFault::Full);
        let answer = tab.post("/", &body).await;
        assert_eq!(stage.ours(&answer), OurPage::Starting { typed: hello() });
        stage.watch.machines_take(Duration::from_secs(11));
        tab.get("/").await;
    });
    let [starting, full, late] = &lines[..] else {
        panic!("{lines:#?}")
    };
    for (line, why) in [
        (starting, "StillStarting"),
        (full, "Full"),
        (late, "NoAnswerInTime"),
    ] {
        assert!(line.contains(&format!("why={why}")), "{line}");
        assert!(!line.contains("hello") && !line.contains(ANA), "{line}");
    }
}

/// A whole class can come at once, and each of their pages asks.
#[test]
fn many_at_once_get_one_line_for_each_reason_and_the_rest_is_counted() {
    let lines = lines(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        for _ in 0..50 {
            fails(&stage, &tab, FleetFault::StillStarting).await;
        }
        fails(&stage, &tab, FleetFault::Full).await;
        stage.clock.pass(9);
        fails(&stage, &tab, FleetFault::StillStarting).await;
        stage.clock.pass(1);
        fails(&stage, &tab, FleetFault::StillStarting).await;
    });
    let [first, full, later] = &lines[..] else {
        panic!("{lines:#?}")
    };
    assert!(
        first.contains("why=StillStarting unsaid_before=0"),
        "{first}"
    );
    assert!(full.contains("why=Full unsaid_before=0"), "{full}");
    assert!(
        later.contains("why=StillStarting unsaid_before=50"),
        "{later}"
    );
}

/// The page is the same for each reason, so without this nobody could find out that the database can't be read.
#[test]
fn the_log_says_why_the_database_or_the_ledger_failed_a_page() {
    let lines = lines(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        let failed = |typed| OurPage::Failed {
            offers_normal_app: true,
            typed,
        };
        stage.live.faults.next(LiveCall::Access, LiveFault::Fails);
        let answer = tab.post("/", &body).await;
        assert_eq!(stage.ours(&answer), failed(hello()));
        stage
            .ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        assert_eq!(stage.ours(&tab.get("/").await), failed(None));
    });
    let [database, ledger] = &lines[..] else {
        panic!("{lines:#?}")
    };
    assert!(
        database.contains("error=the database failed: "),
        "{database}"
    );
    assert!(ledger.contains("error=the ledger: "), "{ledger}");
    for line in [database, ledger] {
        assert!(!line.contains("hello") && !line.contains(ANA), "{line}");
    }
}

/// Whoever loads a broken page again and again must not fill the disk.
#[test]
fn a_page_that_fails_again_and_again_gets_one_line_in_ten_seconds() {
    let lines = lines(async {
        let stage = Stage::new().await;
        stage.moves_to(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Current).await;
        let database_fails = async || {
            stage.live.faults.next(LiveCall::Access, LiveFault::Fails);
            tab.get("/").await;
        };
        for _ in 0..50 {
            database_fails().await;
        }
        // The ledger has a line of its own.
        stage
            .ledger
            .faults
            .next(LedgerCall::Read, LedgerFault::Fails);
        tab.get("/").await;
        stage.clock.pass(9);
        database_fails().await;
        stage.clock.pass(1);
        database_fails().await;
    });
    let [first, ledger, later] = &lines[..] else {
        panic!("{lines:#?}")
    };
    assert!(first.contains("the database failed"), "{first}");
    assert!(first.contains("unsaid_before=0"), "{first}");
    assert!(ledger.contains("the ledger"), "{ledger}");
    assert!(ledger.contains("unsaid_before=0"), "{ledger}");
    assert!(later.contains("unsaid_before=50"), "{later}");
}
