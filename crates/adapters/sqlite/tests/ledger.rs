#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use std::fs;
use std::sync::Arc;
use support::{Database, Process, files, fixtures};
use yours_adapter_sqlite::{OpenError, SqliteLedger, WriteProbe};
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::{OperationState, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::version::{Base, UpdateState, WishState};
use yours_testkit::build::{at, operation, person, release};

#[tokio::test]
async fn shared_ledger_suite_on_sqlite() {
    yours_testkit::suite::ledger::run(async || {
        let directory = Arc::new(tempfile::tempdir().unwrap());
        yours_testkit::suite::ledger::Setup {
            open: Box::new(move || {
                let directory = Arc::clone(&directory);
                Box::pin(async move {
                    let ledger = SqliteLedger::open(&directory.path().join("ledger.sqlite"))
                        .await
                        .expect("open SQLite for the shared ledger suite");
                    Arc::new(ledger) as Arc<dyn Ledger>
                })
            }),
        }
    })
    .await;
}

async fn durable(action: &str, change_expected: impl FnOnce(&mut fixtures::Rows)) {
    let database = Database::new();
    database.seeded().await;
    let mut child = Process::spawn(&database.path, "store", action);
    child.expect("stored");
    child.kill();
    let ledger = database.open().await;
    let mut expected = fixtures::rows();
    change_expected(&mut expected);
    assert_eq!(fixtures::read(&ledger).await.unwrap(), expected);
    let mut bases: Vec<_> = expected
        .base
        .iter()
        .cloned()
        .chain([expected.other_base.clone()])
        .collect();
    if action == "base-insert" {
        bases.push(fixtures::base("base-three", "point-added"));
    }
    assert_bases(&ledger, bases).await;
    let mut machines = vec![expected.machine, expected.other_machine];
    if action == "machine-insert" {
        let added = fixtures::other_machine("machine-added");
        assert_eq!(
            ledger.machine(&added.id).await.unwrap(),
            Some(added.clone())
        );
        machines.push(added);
    }
    assert_machines(&ledger, machines).await;
    assert_eq!(ledger.versions().await.unwrap(), vec![expected.version]);
    assert_eq!(ledger.updates().await.unwrap(), vec![expected.update]);
    let mut plans = vec![expected.plan];
    if action == "plan" {
        let second = fixtures::plan("second-fork");
        assert_eq!(
            ledger.operation(&second.id).await.unwrap(),
            Some(second.clone())
        );
        plans.push(second);
    }
    assert_eq!(ledger.open_operations().await.unwrap(), plans);
    // The adapter must encounter the crashed file before any raw SQLite recovery.
    files::integrity(&database.path);
}

async fn assert_machines(ledger: &dyn Ledger, mut expected: Vec<MachineRecord>) {
    let mut actual = ledger.machines().await.unwrap();
    expected.sort_by(|a, b| a.id.cmp(&b.id));
    actual.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(actual, expected);
}

async fn assert_bases(ledger: &dyn Ledger, mut expected: Vec<Base>) {
    let mut actual = ledger.bases().await.unwrap();
    expected.sort_by(|a, b| a.release.cmp(&b.release));
    actual.sort_by(|a, b| a.release.cmp(&b.release));
    assert_eq!(actual, expected);
    for base in expected {
        assert_eq!(
            ledger.base(&base.release).await.unwrap(),
            Some(base.clone())
        );
    }
}

macro_rules! stored {
    ($name:ident, $action:literal, $change:expr) => {
        #[tokio::test]
        async fn $name() {
            durable($action, $change).await;
        }
    };
}

stored!(stored_machine_survives_sigkill, "machine", |r| r
    .machine
    .state =
    MachineState::Gone);
stored!(
    stored_machine_insert_survives_sigkill,
    "machine-insert",
    |_| {}
);
stored!(stored_version_survives_sigkill, "version", |r| r
    .version
    .state =
    WishState::Live);
stored!(stored_approval_survives_sigkill, "approval", |r| {
    r.approval.by = person("second-owner");
    r.approval.at = at(20);
});
stored!(stored_withdrawal_survives_sigkill, "withdrawal", |r| r
    .approval
    .taken_back =
    Some(at(30)));
stored!(stored_update_survives_sigkill, "update", |r| r
    .update
    .state =
    UpdateState::Switching);
stored!(stored_plan_survives_sigkill, "plan", |_| {});
stored!(stored_step_survives_sigkill, "step", |r| r.plan.steps[0]
    .state =
    StepState::Done(json!({"id":"net-7"})));
stored!(stored_operation_state_survives_sigkill, "state", |r| r
    .plan
    .state =
    OperationState::Undoing);
stored!(stored_base_insert_survives_sigkill, "base-insert", |_| {});
stored!(
    stored_base_replacement_survives_sigkill,
    "base-replace",
    |r| {
        r.base = Some(fixtures::base("base-one", "point-replacement"));
    }
);
stored!(stored_base_removal_survives_sigkill, "base-remove", |r| r
    .base =
    None);

async fn interrupted(action: &str) {
    let database = Database::new();
    database.seeded().await;
    let mut child = Process::spawn(&database.path, "interrupt", action);
    child.expect("ready");
    let before = files::snapshot(database.directory.path());
    child.send("write");
    child.expect("uncommitted");
    files::write_is_locked(&database.path);
    files::uncommitted_bytes(database.directory.path(), &before);
    child.kill();
    let ledger = database.open().await;
    assert_eq!(fixtures::read(&ledger).await.unwrap(), fixtures::rows());
    let original = fixtures::rows();
    assert_bases(&ledger, vec![original.base.unwrap(), original.other_base]).await;
    assert_machines(&ledger, vec![original.machine, original.other_machine]).await;
    assert_eq!(
        ledger.open_operations().await.unwrap(),
        vec![fixtures::rows().plan]
    );
    assert_eq!(
        ledger.operation(&operation("second-fork")).await.unwrap(),
        None
    );
    files::integrity(&database.path);
}

#[tokio::test]
async fn killed_machine_replacement_preserves_old_row() {
    interrupted("machine").await;
}

#[tokio::test]
async fn killed_step_write_preserves_old_plan() {
    interrupted("step").await;
}

#[tokio::test]
async fn killed_plan_insert_does_not_invent_a_row() {
    interrupted("plan").await;
}

#[tokio::test]
async fn killed_base_replacement_preserves_old_point_and_other_release() {
    interrupted("base-replace").await;
}

#[tokio::test]
async fn killed_base_removal_preserves_both_releases() {
    interrupted("base-remove").await;
}

#[tokio::test]
async fn failed_base_save_can_be_removed_and_replaced_after_restart() {
    let database = Database::new();
    database.seeded().await;
    let mut child = Process::spawn(&database.path, "ambiguous-base", "");
    child.expect("failed-save");
    let mut expected = fixtures::rows();
    expected.base = Some(fixtures::base("base-one", "point-error-answer"));
    // An independent file reader observes the point despite the failed save answer.
    {
        let ledger = database.open().await;
        assert_eq!(fixtures::read(&ledger).await.unwrap(), expected);
        assert_bases(
            &ledger,
            vec![expected.base.clone().unwrap(), expected.other_base.clone()],
        )
        .await;
    }
    child.send("replace");
    child.expect("stored");
    child.kill();
    let ledger = database.open().await;
    expected.base = Some(fixtures::base("base-one", "point-replacement"));
    assert_eq!(fixtures::read(&ledger).await.unwrap(), expected);
    assert_bases(&ledger, vec![expected.base.unwrap(), expected.other_base]).await;
    assert_eq!(ledger.base(&release("base-three")).await.unwrap(), None);
    files::integrity(&database.path);
}

#[tokio::test]
async fn runner_plan_and_started_step_are_durable_before_the_call() {
    let database = Database::new();
    let mut child = Process::spawn(&database.path, "runner", "");
    child.expect("acting");
    // This message comes from inside Step::run, not from a runner hook.
    child.kill();
    let ledger = database.open().await;
    let mut expected = fixtures::plan("fork");
    expected.steps[0].state = StepState::Started;
    assert_eq!(
        ledger.operation(&expected.id).await.unwrap(),
        Some(expected.clone())
    );
    assert_eq!(ledger.open_operations().await.unwrap(), vec![expected]);
}

#[tokio::test]
async fn two_processes_preserve_changes_to_different_steps() {
    let database = Database::new();
    database.seeded().await;
    let mut first = Process::spawn(&database.path, "race-held", "0");
    let mut second = Process::spawn(&database.path, "race", "1");
    first.expect("ready");
    second.expect("ready");
    first.send("write");
    first.expect("writing");
    first.expect("uncommitted");
    files::write_is_locked(&database.path);
    second.send("write");
    second.expect("writing");
    first.send("commit");
    first.expect("stored");
    second.expect("stored");
    first.kill();
    second.kill();
    let ledger = database.open().await;
    let mut expected = fixtures::rows();
    expected.plan.steps[0].state = StepState::Done(json!({"writer":0}));
    expected.plan.steps[1].state = StepState::Done(json!({"writer":1}));
    assert_eq!(fixtures::read(&ledger).await.unwrap(), expected);
    files::integrity(&database.path);
}

#[tokio::test]
async fn two_processes_cannot_replace_the_same_operation_id() {
    let database = Database::new();
    database.seeded().await;
    let mut first = Process::spawn(&database.path, "duplicate", "first");
    let mut second = Process::spawn(&database.path, "duplicate", "second");
    first.expect("ready");
    second.expect("ready");
    first.send("write");
    second.send("write");
    // Both report their typed result to separate files in the test directory.
    first.expect("result");
    second.expect("result");
    first.kill();
    second.kill();
    let read = |name| fs::read_to_string(database.directory.path().join(name)).unwrap();
    let results = [read("first.result"), read("second.result")];
    assert_eq!(results.iter().filter(|r| r.as_str() == "stored").count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| r.as_str() == "already-there")
            .count(),
        1
    );
    let winner = if results[0] == "stored" {
        "first"
    } else {
        "second"
    };
    let mut expected = fixtures::plan("contended");
    expected.input = json!({"writer":winner});
    let ledger = database.open().await;
    assert_eq!(
        ledger.operation(&expected.id).await.unwrap(),
        Some(expected.clone())
    );
    assert_eq!(
        ledger.open_operations().await.unwrap(),
        vec![fixtures::rows().plan, expected]
    );
}

async fn refused_untouched(database: &Database, check: impl FnOnce(OpenError)) {
    let before = files::snapshot(database.directory.path());
    let error = SqliteLedger::open(&database.path).await.unwrap_err();
    // Check side effects even when the error has the wrong type.
    assert_eq!(files::snapshot(database.directory.path()), before);
    check(error);
}

#[tokio::test]
async fn half_written_file_is_damaged_and_untouched() {
    let database = Database::new();
    files::fixture(&database.path, 1);
    let bytes = fs::read(&database.path).unwrap();
    fs::write(&database.path, &bytes[..37]).unwrap();
    refused_untouched(&database, |e| {
        assert!(matches!(e, OpenError::Damaged { .. }), "{e:?}")
    })
    .await;
}

#[tokio::test]
async fn damaged_sqlite_page_is_rejected_and_untouched() {
    let database = Database::new();
    files::fixture(&database.path, 1);
    let mut bytes = fs::read(&database.path).unwrap();
    // Byte 100 is the first page's b-tree type, not a row/schema detail.
    bytes[100] = 0xff;
    fs::write(&database.path, bytes).unwrap();
    refused_untouched(&database, |e| {
        assert!(matches!(e, OpenError::Damaged { .. }), "{e:?}")
    })
    .await;
}

#[tokio::test]
async fn existing_empty_file_is_not_silently_initialized() {
    let database = Database::new();
    fs::write(&database.path, []).unwrap();
    refused_untouched(&database, |e| {
        assert!(matches!(e, OpenError::Damaged { .. }), "{e:?}")
    })
    .await;
}

#[tokio::test]
async fn old_format_has_its_own_error_and_is_untouched() {
    let database = Database::new();
    files::fixture(&database.path, 0);
    refused_untouched(&database, |e| {
        assert_eq!(
            e,
            OpenError::OldFormat {
                found: 0,
                supported: 2
            }
        )
    })
    .await;
}

#[tokio::test]
async fn newer_format_has_its_own_error_and_is_untouched() {
    let database = Database::new();
    files::fixture(&database.path, 3);
    refused_untouched(&database, |e| {
        assert_eq!(
            e,
            OpenError::NewerFormat {
                found: 3,
                supported: 2
            }
        )
    })
    .await;
}

#[tokio::test]
async fn new_file_is_sqlite_in_the_current_format() {
    let database = Database::new();
    let ledger = database.open().await;
    assert_eq!(ledger.machines().await.unwrap(), vec![]);
    let connection =
        Connection::open_with_flags(&database.path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(
        version, 2,
        "the format marker must describe newly created ledgers too"
    );
    files::integrity(&database.path);
}

#[tokio::test]
async fn read_only_storage_is_a_typed_failure_and_preserves_rows() {
    let database = Database::new();
    database.seeded().await;
    let before = files::snapshot(database.directory.path());
    let permissions = files::ReadOnly::set(&database.path);
    match SqliteLedger::open(&database.path).await {
        Err(OpenError::ReadOnly { why }) => assert!(!why.is_empty()),
        Ok(ledger) => {
            let result = fixtures::change(&ledger, "machine").await;
            assert!(
                matches!(result, Err(LedgerError::Failed { ref why }) if !why.is_empty()),
                "{result:?}"
            );
        }
        Err(other) => panic!("expected a typed read-only error, got {other:?}"),
    }
    assert_eq!(files::snapshot(database.directory.path()), before);
    drop(permissions);
    assert_eq!(
        fixtures::read(&database.open().await).await.unwrap(),
        fixtures::rows()
    );
}

#[test]
fn tools_sigkill_and_uncommitted_file_probe_work() {
    for mode in ["DELETE", "WAL"] {
        check_raw_crash(mode);
    }
}

fn check_raw_crash(mode: &str) {
    let database = Database::new();
    files::fixture(&database.path, 1);
    Connection::open(&database.path)
        .unwrap()
        .pragma_update(None, "journal_mode", mode)
        .unwrap();
    let before = files::snapshot(database.directory.path());
    let mut child = Process::spawn(&database.path, "raw-interrupt", "");
    child.expect("uncommitted");
    files::write_is_locked(&database.path);
    files::uncommitted_bytes(database.directory.path(), &before);
    child.kill();
    files::integrity(&database.path);
    let connection = Connection::open(&database.path).unwrap();
    let value: String = connection
        .query_row("SELECT value FROM witness", [], |row| row.get(0))
        .unwrap();
    assert_eq!(value, "before");
}

#[test]
fn tools_committed_acknowledgement_precedes_sigkill() {
    let database = Database::new();
    files::fixture(&database.path, 1);
    let mut child = Process::spawn(&database.path, "raw-store", "");
    child.expect("stored");
    child.kill();
    let connection = Connection::open(&database.path).unwrap();
    let value: String = connection
        .query_row("SELECT value FROM witness", [], |row| row.get(0))
        .unwrap();
    assert_eq!(value, "after");
}

#[test]
fn tools_permissions_are_real_and_restored() {
    let database = Database::new();
    files::fixture(&database.path, 1);
    let before = files::snapshot(database.directory.path());
    let guard = files::ReadOnly::set(&database.path);
    let connection =
        Connection::open_with_flags(&database.path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let error = connection
        .execute("UPDATE witness SET value='forbidden'", [])
        .unwrap_err();
    assert_eq!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::ReadOnly)
    );
    drop(connection);
    drop(guard);
    assert_eq!(files::snapshot(database.directory.path()), before);
    Connection::open(&database.path)
        .unwrap()
        .execute("UPDATE witness SET value='writable'", [])
        .unwrap();
}

#[test]
fn tools_bad_file_fixtures_are_actually_damaged() {
    for truncate in [true, false] {
        let database = Database::new();
        files::fixture(&database.path, 1);
        let mut bytes = fs::read(&database.path).unwrap();
        if truncate {
            bytes.truncate(37);
        } else {
            bytes[100] = 0xff;
        }
        fs::write(&database.path, bytes).unwrap();
        let connection =
            Connection::open_with_flags(&database.path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        assert!(
            connection
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .is_err()
        );
    }
}

#[test]
fn tools_header_only_wal_is_not_an_uncommitted_page() {
    let database = Database::new();
    files::fixture(&database.path, 1);
    let before = files::snapshot(database.directory.path());
    let mut header = [0_u8; 32];
    header[8..12].copy_from_slice(&4096_u32.to_be_bytes());
    fs::write(database.path.with_file_name("ledger.sqlite-wal"), header).unwrap();
    let rejected = std::panic::catch_unwind(|| {
        files::uncommitted_bytes(database.directory.path(), &before);
    });
    assert!(
        rejected.is_err(),
        "a WAL header alone is not a flushed page"
    );
}

#[test]
fn tools_lost_reply_is_one_shot_and_does_not_undo_a_commit() {
    let database = Database::new();
    files::fixture(&database.path, 1);
    let fault = support::reply::LoseFirstReply::default();
    let mut connection = Connection::open(&database.path).unwrap();
    for (value, reply) in [
        ("error-answer", Err(support::reply::lost_reply())),
        ("replacement", Ok(())),
    ] {
        let transaction = connection.transaction().unwrap();
        transaction
            .execute("UPDATE witness SET value=?1", [value])
            .unwrap();
        fault.uncommitted();
        transaction.commit().unwrap();
        assert_eq!(fault.committed(), reply);
        let reader = Connection::open(&database.path).unwrap();
        let stored: String = reader
            .query_row("SELECT value FROM witness", [], |row| row.get(0))
            .unwrap();
        assert_eq!(stored, value);
    }
}

#[test]
fn tools_child_exit_protocol_finishes_without_killing() {
    let database = Database::new();
    files::fixture(&database.path, 1);
    let mut child = Process::spawn(&database.path, "raw-store", "");
    child.expect("stored");
    child.finish();
}
