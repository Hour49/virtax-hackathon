//! What tests/ could not cover before the tables existed.

use super::*;
use rusqlite::Connection;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::task::Poll;
use tempfile::TempDir;
use yours_core::ids::Hash;
use yours_core::machine::MachineState;
use yours_core::operation::PlannedStep;
use yours_core::version::{UpdateState, WishState};
use yours_testkit::build::{Visitor, asked, at, machine, operation, person, release, version};

fn place() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("ledger.sqlite");
    (folder, path)
}

fn names(folder: &TempDir) -> Vec<String> {
    let files = fs::read_dir(folder.path()).unwrap();
    let name = |file: fs::DirEntry| file.file_name().into_string().unwrap();
    let mut names: Vec<_> = files.map(|file| name(file.unwrap())).collect();
    names.sort();
    names
}

fn a_machine(id: &str) -> MachineRecord {
    MachineRecord {
        id: machine(id),
        ..Visitor::new("ana").machine()
    }
}

fn a_plan(id: &str) -> Operation {
    let step = PlannedStep {
        name: "network".to_owned(),
        state: StepState::Waiting,
    };
    Operation {
        id: operation(id),
        kind: "make-fork".to_owned(),
        input: json!({ "secret": "words" }),
        steps: vec![step],
        state: OperationState::Open,
    }
}

fn an_update(id: &str) -> UpdateRecord {
    UpdateRecord {
        id: UpdateId::new(id).unwrap(),
        from: release("release-1"),
        to: release("release-2"),
        state: UpdateState::Planned,
        switch: None,
        versions: [].into(),
    }
}

fn a_yes(build: &str) -> Approval {
    Approval {
        build: BuildHash(Hash::of(build.as_bytes())),
        by: person("owner"),
        at: at(1),
        taken_back: None,
    }
}

/// Two rows in each table that has a list.
async fn seeded(path: &Path) -> SqliteLedger {
    let ledger = SqliteLedger::open(path).await.unwrap();
    for id in ["bad", "good"] {
        ledger.save_machine(&a_machine(id)).await.unwrap();
        ledger.save_version(&asked(id)).await.unwrap();
        ledger.save_update(&an_update(id)).await.unwrap();
        ledger.add_operation(&a_plan(id)).await.unwrap();
        ledger.approve(&a_yes(id)).await.unwrap();
    }
    ledger
}

/// The error names the table and the row, and never what is in it.
fn names_the_row<T: std::fmt::Debug>(answer: Result<T, LedgerError>, table: &str, damage: &str) {
    let Err(LedgerError::Damaged { why }) = answer else {
        panic!("{damage}: {answer:?}")
    };
    assert!(why.starts_with(&format!("{table}, row bad: ")), "{why}");
    assert!(!why.contains("words"), "{why}");
}

#[tokio::test]
async fn a_damaged_row_is_an_error_that_names_it_and_the_others_stay() {
    for (table, damage) in [
        ("machines", "state = 'flying'"),
        ("machines", "operation = 'NOT AN ID'"),
        ("machines", "rest = '{\"words\"'"),
        ("machines", "rest = '[]'"),
        ("machines", "rest = json_remove(rest, '$.disk')"),
        ("machines", "rest = json_set(rest, '$.state', 'gone')"),
        // It would read as "not built yet".
        ("versions", "rest = json_remove(rest, '$.build')"),
        ("versions", "rest = json_set(rest, '$.words', 7)"),
        ("versions", "sharing = 'words'"),
        // It would read as "no switch was planned".
        ("updates", "rest = json_remove(rest, '$.switch')"),
        ("updates", "rest = json_set(rest, '$.words', 1)"),
        ("operations", "state = 'opne'"),
        (
            "operations",
            "rest = json_set(rest, '$.steps[0].state', 'words')",
        ),
    ] {
        let (_folder, path) = place();
        drop(seeded(&path).await);
        let raw = Connection::open(&path).unwrap();
        let sql = format!("UPDATE {table} SET {damage} WHERE id = 'bad'");
        assert_eq!(raw.execute(&sql, []).unwrap(), 1);

        // One bad row does not close the file.
        let ledger = SqliteLedger::open(&path).await.unwrap();
        let (bad, good) = (operation("bad"), operation("good"));
        match table {
            "machines" => {
                names_the_row(ledger.machine(&machine("bad")).await, table, damage);
                names_the_row(ledger.machines().await, table, damage);
                let other = ledger.machine(&machine("good")).await;
                assert_eq!(other, Ok(Some(a_machine("good"))));
            }
            "versions" => {
                names_the_row(ledger.version(&version("bad")).await, table, damage);
                names_the_row(ledger.versions().await, table, damage);
                let other = ledger.version(&version("good")).await;
                assert_eq!(other, Ok(Some(asked("good"))));
            }
            "updates" => {
                let bad = UpdateId::new("bad").unwrap();
                names_the_row(ledger.update(&bad).await, table, damage);
                names_the_row(ledger.updates().await, table, damage);
            }
            _ => {
                names_the_row(ledger.operation(&bad).await, table, damage);
                names_the_row(ledger.open_operations().await, table, damage);
                // Nor is it repaired by accident.
                let started = ledger.set_step(&bad, 0, &StepState::Started).await;
                names_the_row(started, table, damage);
                assert_eq!(ledger.operation(&good).await, Ok(Some(a_plan("good"))));
            }
        }
    }
}

#[tokio::test]
async fn a_damaged_approval_is_not_a_yes() {
    let (_folder, path) = place();
    let ledger = seeded(&path).await;
    let raw = Connection::open(&path).unwrap();
    let build = a_yes("bad").build;
    for damage in ["at = -1", "\"by\" = ''", "taken_back = -1"] {
        ledger.approve(&a_yes("bad")).await.unwrap();
        let sql = format!("UPDATE approvals SET {damage} WHERE build = ?");
        assert_eq!(raw.execute(&sql, [build.0.as_str()]).unwrap(), 1);
        for answer in [
            ledger.approval(&build).await.map(|_| ()),
            ledger.take_back(&build, at(2)).await,
        ] {
            assert!(
                matches!(&answer, Err(LedgerError::Damaged { why }) if why.contains(build.0.as_str())),
                "{damage}: {answer:?}"
            );
        }
    }
}

#[tokio::test]
async fn every_commit_is_on_the_disk_before_the_answer() {
    let (_folder, path) = place();
    let ledger = SqliteLedger::open(&path).await.unwrap();
    let settings = ledger.0.read(|on| {
        let synchronous = on.pragma_query_value(None, "synchronous", |row| row.get(0));
        let journal = on.pragma_query_value(None, "journal_mode", |row| row.get(0));
        Ok((synchronous.unwrap(), journal.unwrap()))
    });
    // 3 is EXTRA. A process kill cannot show the difference, only a power cut could.
    assert_eq!(settings.await, Ok((3, "delete".to_owned())));
}

/// Otherwise two processes could both read a plan, and one of the changes would fail or be lost.
#[tokio::test]
async fn a_change_has_the_write_lock_before_it_reads() {
    let (_folder, path) = place();
    let ledger = SqliteLedger::open(&path).await.unwrap();
    let locked = ledger.0.write(move |_| {
        let other = Connection::open(&path).unwrap();
        other.busy_timeout(std::time::Duration::ZERO).unwrap();
        Ok(other.execute_batch("BEGIN IMMEDIATE").is_err())
    });
    assert_eq!(locked.await, Ok(true));
}

/// A call is made when its future is first polled.
#[tokio::test]
async fn a_cancelled_write_never_lands_after_a_later_one() {
    let (_folder, path) = place();
    let ledger = SqliteLedger::open(&path).await.unwrap();
    let mut row = a_machine("one");
    for _ in 0..50 {
        row.state = MachineState::Running;
        let mut cancelled = ledger.save_machine(&row);
        std::future::poll_fn(|context| {
            let _ = cancelled.as_mut().poll(context);
            Poll::Ready(())
        })
        .await;
        drop(cancelled);
        row.state = MachineState::Retiring;
        ledger.save_machine(&row).await.unwrap();
        assert_eq!(ledger.machine(&row.id).await, Ok(Some(row.clone())));
    }
}

/// The lock is only released by another task of the same runtime. If the call held up the runtime,
/// that task would never come to it.
#[tokio::test]
async fn a_call_that_waits_for_the_disk_holds_up_nobody() {
    let (_folder, path) = place();
    let ledger = SqliteLedger::open(&path).await.unwrap();
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let row = asked("steps");
    let release = async { other.execute_batch("COMMIT").unwrap() };
    let (saved, ()) = tokio::join!(biased; ledger.save_version(&row), release);
    assert_eq!(saved, Ok(()));
    assert_eq!(row.state, WishState::Asked);
}

#[tokio::test]
async fn a_new_file_has_its_name_only_when_it_is_whole() {
    let (folder, path) = place();
    // What a crash of a process with our number left.
    let left = format!("ledger.sqlite.new-{}", std::process::id());
    fs::write(folder.path().join(&left), "half a file").unwrap();
    fs::write(folder.path().join(format!("{left}-journal")), "half").unwrap();
    let ledger = SqliteLedger::open(&path).await.unwrap();
    ledger.save_machine(&a_machine("one")).await.unwrap();
    assert_eq!(names(&folder), ["ledger.sqlite"]);
    let same = SqliteLedger::open(&path).await.unwrap();
    assert_eq!(same.machines().await, Ok(vec![a_machine("one")]));
}

#[tokio::test]
async fn a_lost_file_is_not_replaced_while_its_journal_is_there() {
    for ending in ["-journal", "-wal"] {
        let (folder, path) = place();
        let left = format!("ledger.sqlite{ending}");
        fs::write(folder.path().join(&left), "rows").unwrap();
        let opened = SqliteLedger::open(&path).await;
        assert!(matches!(opened, Err(OpenError::Damaged { .. })));
        assert_eq!(names(&folder), [left]);
    }
}

#[tokio::test]
async fn a_file_of_another_program_is_left_alone() {
    let (folder, path) = place();
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("CREATE TABLE machines (id TEXT); PRAGMA user_version = 1")
        .unwrap();
    let before = fs::read(&path).unwrap();
    let opened = SqliteLedger::open(&path).await;
    assert!(matches!(opened, Err(OpenError::Damaged { .. })));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(names(&folder), ["ledger.sqlite"]);
}
