//! What an update leaves in the log. A process of its own, for the reason given in `frame/log.rs`.
#![allow(clippy::unwrap_used, clippy::panic, dead_code)]

#[path = "updates/stage.rs"]
mod stage;

use stage::{Piece, Stage, go_on, is_fine, next_release, not_now, over, question};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use yours_core::ports::ledger::LedgerError;
use yours_updates::run::{How, Now};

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

impl Log {
    fn begins(&self) -> tracing::subscriber::DefaultGuard {
        let writer = self.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::set_default(subscriber)
    }

    /// The lines about an update, without what stands before them.
    fn lines(&self) -> Vec<String> {
        let log = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        let ours = log
            .lines()
            .filter_map(|line| line.split_once("control::updates: "));
        ours.map(|(_, line)| line.to_owned()).collect()
    }
}

const HERS: &str = "the words of a pupil";

#[tokio::test(start_paused = true)]
async fn each_turn_of_an_update_is_one_line_with_ids_and_numbers() {
    let log = Log::default();
    let _here = log.begins();
    let stage = Stage::new([]).await;
    let why = HERS.to_owned();
    stage.script.add([
        go_on(),
        not_now(HERS),
        not_now(HERS),
        go_on(),
        go_on(),
        Piece::Says(Now::WaitsForOwner(vec![question()])),
        go_on(),
        over(How::Stopped { why }),
    ]);
    stage.work.begin(&next_release()).await.unwrap();
    stage.passes(20).await;
    stage.work.owner_says(&is_fine()).await.unwrap();
    stage.a_moment().await;
    let id = "a".repeat(32);
    let at = format!("update={id} state=Migrated");
    let expected = [
        format!("an update begins update={id} release=release-2"),
        format!("the update waits, and tries again {at} seconds=5"),
        format!("the update waits, and tries again {at} seconds=10"),
        format!("the update goes on update={id}"),
        format!("the update waits for the owner {at} questions=1"),
        format!("the update goes on update={id}"),
        format!("the update is over update={id} switched=false"),
    ];
    assert_eq!(log.lines(), expected);
}

/// The ledger is why it waits, so nobody can say which update it is.
#[tokio::test(start_paused = true)]
async fn a_ledger_that_is_away_costs_the_line_only_the_id() {
    let log = Log::default();
    let _here = log.begins();
    let why = HERS.to_owned();
    let stage = Stage::with(Err(LedgerError::Failed { why }), [not_now(HERS)]).await;
    assert!(stage.is_running());
    assert_eq!(log.lines(), ["the update waits, and tries again seconds=5"]);
}
