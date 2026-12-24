//! A separate OS process. ACKs are flushed while the live connection remains open.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[allow(dead_code)]
mod fixtures;
mod reply;

use rusqlite::Connection;
use serde_json::json;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use yours_adapter_sqlite::{SqliteLedger, WriteProbe};
use yours_core::Answer;
use yours_core::operation::{
    Found, Made, NewOperation, NoHook, Runner, SoFar, Step, StepError, StepState,
};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_testkit::build::operation;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn signal(message: &str) {
    println!("{message}");
    io::stdout().flush().unwrap();
}

fn receive(expected: &str) {
    let mut line = String::new();
    assert_ne!(
        io::stdin().read_line(&mut line).unwrap(),
        0,
        "parent disconnected"
    );
    assert_eq!(line.trim_end(), expected);
}

struct PauseWrite;

impl WriteProbe for PauseWrite {
    fn uncommitted(&self) {
        signal("uncommitted");
        receive("commit");
    }

    fn committed(&self) -> std::result::Result<(), LedgerError> {
        Ok(())
    }
}

struct ExternalCall(&'static str);

impl Step for ExternalCall {
    fn name(&self) -> &str {
        self.0
    }

    fn run<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(async {
            signal("acting");
            receive("finish-call");
            Ok(json!({"id":"external-resource"}))
        })
    }

    fn look<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async { Ok(Found::Never) })
    }

    fn undo<'a>(&'a self, _: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async { Ok(()) })
    }
}

async fn run_operation(ledger: SqliteLedger) -> Result<()> {
    let planned = fixtures::plan("fork");
    let new = NewOperation {
        id: planned.id,
        kind: planned.kind,
        input: planned.input,
    };
    let steps: Vec<Box<dyn Step>> = vec![
        Box::new(ExternalCall("network")),
        Box::new(ExternalCall("machine")),
    ];
    Runner::new(Arc::new(ledger), Arc::new(NoHook))
        .start(new, &steps)
        .await?;
    Ok(())
}

async fn race(ledger: &SqliteLedger, action: &str) -> Result<()> {
    signal("ready");
    receive("write");
    signal("writing");
    let index: usize = action.parse()?;
    ledger
        .set_step(
            &operation("fork"),
            index,
            &StepState::Done(json!({"writer":index})),
        )
        .await?;
    Ok(())
}

async fn duplicate(ledger: &SqliteLedger, path: &Path, action: &str) -> Result<()> {
    signal("ready");
    receive("write");
    let mut plan = fixtures::plan("contended");
    plan.input = json!({"writer":action});
    let answer = match ledger.add_operation(&plan).await {
        Ok(()) => "stored",
        Err(LedgerError::AlreadyThere) => "already-there",
        Err(other) => return Err(Box::new(other)),
    };
    std::fs::write(path.with_file_name(format!("{action}.result")), answer)?;
    signal("result");
    receive("exit");
    Ok(())
}

fn raw(path: &Path, mode: &str) -> Result<()> {
    let mut connection = Connection::open(path)?;
    let transaction = connection.transaction()?;
    transaction.execute("UPDATE witness SET value='after'", [])?;
    if mode == "raw-interrupt" {
        transaction.cache_flush()?;
        signal("uncommitted");
        receive("commit");
    }
    transaction.commit()?;
    signal("stored");
    receive("exit");
    Ok(())
}

async fn ambiguous_base(path: &Path) -> Result<()> {
    let ledger =
        SqliteLedger::open_with_probe(path, Arc::new(reply::LoseFirstReply::default())).await?;
    let uncertain = fixtures::base("base-one", "point-error-answer");
    assert_eq!(ledger.save_base(&uncertain).await, Err(reply::lost_reply()));
    signal("failed-save");
    receive("replace");
    ledger.remove_base(&uncertain.release).await?;
    assert_eq!(ledger.base(&uncertain.release).await?, None);
    let replacement = fixtures::base("base-one", "point-replacement");
    ledger.save_base(&replacement).await?;
    assert_eq!(
        ledger.base(&replacement.release).await?,
        Some(replacement.clone())
    );
    let mut bases = ledger.bases().await?;
    bases.sort_by(|a, b| a.release.cmp(&b.release));
    assert_eq!(
        bases,
        vec![replacement, fixtures::base("base-two", "point-untouched")]
    );
    signal("stored");
    receive("exit");
    Ok(())
}

async fn work(path: &Path, mode: &str, action: &str) -> Result<()> {
    if mode == "raw-interrupt" || mode == "raw-store" {
        return raw(path, mode);
    }
    if mode == "ambiguous-base" {
        return ambiguous_base(path).await;
    }
    let ledger = if mode == "interrupt" || mode == "race-held" {
        SqliteLedger::open_with_probe(path, Arc::new(PauseWrite)).await?
    } else {
        SqliteLedger::open(path).await?
    };
    match mode {
        "runner" => return run_operation(ledger).await,
        "duplicate" => return duplicate(&ledger, path, action).await,
        "race" | "race-held" => race(&ledger, action).await?,
        "store" => fixtures::change(&ledger, action).await?,
        "interrupt" => {
            signal("ready");
            receive("write");
            fixtures::change(&ledger, action).await?;
        }
        other => return Err(format!("unknown worker mode: {other}").into()),
    }
    // The adapter stays in this scope across the ACK and the parent's SIGKILL.
    signal("stored");
    receive("exit");
    Ok(())
}

fn main() -> Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let path = arguments.next().ok_or("missing database path")?;
    let mode = arguments.next().ok_or("missing mode")?;
    let action = arguments.next().ok_or("missing action")?;
    let runtime = tokio::runtime::Builder::new_current_thread().build()?;
    runtime.block_on(work(
        Path::new(&path),
        &mode.to_string_lossy(),
        &action.to_string_lossy(),
    ))
}
