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
use yours_core::ports::ledger::{Change, change_version};
use yours_core::version::{UpdateState, WishState};
use yours_testkit::build::{
    Visitor, asked, at, built, machine, operation, person, release, version,
};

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
        used_before: Default::default(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: false,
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
                // Also with a state that we can't read: it may still run.
                names_the_row(ledger.machines_there().await, table, damage);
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

/// The field is newer than the format, so a ledger from before it has rows without it.
#[tokio::test]
async fn a_machine_from_before_sleeps_were_counted_has_none_and_a_count_is_kept() {
    let (_folder, path) = place();
    drop(seeded(&path).await);
    let raw = Connection::open(&path).unwrap();
    let old = "SELECT count(*) FROM machines WHERE json_type(rest, '$.sleeps') IS NULL";
    let without: i64 = raw.query_row(old, [], |row| row.get(0)).unwrap();
    assert_eq!(without, 2, "a row with no sleeps looks like an old one");

    let ledger = SqliteLedger::open(&path).await.unwrap();
    let mut slept = ledger.machine(&machine("good")).await.unwrap().unwrap();
    assert_eq!(slept.sleeps, 0);
    slept.sleeps = 7;
    ledger.save_machine(&slept).await.unwrap();
    drop(ledger);
    let ledger = SqliteLedger::open(&path).await.unwrap();
    assert_eq!(ledger.machine(&slept.id).await, Ok(Some(slept)));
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

/// Each has its own connection and its own thread on the same file. Every change of each counts.
#[tokio::test]
async fn two_who_change_a_row_at_the_same_moment_lose_nothing() {
    let (_folder, path) = place();
    let one = Arc::new(SqliteLedger::open(&path).await.unwrap());
    let other = Arc::new(SqliteLedger::open(&path).await.unwrap());
    let row = asked("steps");
    one.replace_version(None, &row).await.unwrap();
    let start = Arc::new(tokio::sync::Barrier::new(2));
    let adds = |ledger: Arc<SqliteLedger>, letter: char| {
        let (row, start) = (row.clone(), start.clone());
        tokio::spawn(async move {
            for _ in 0..50 {
                start.wait().await;
                let add = |now: &VersionRecord| {
                    let mut now = now.clone();
                    let words = format!("{}{letter}", now.words.as_str());
                    now.words = words.try_into().unwrap();
                    Some(now)
                };
                let changed = change_version(&*ledger, row.clone(), add).await;
                assert_eq!(changed, Ok(Change::Stored));
            }
        })
    };
    let (a, b) = (adds(one.clone(), 'a'), adds(other, 'b'));
    a.await.unwrap();
    b.await.unwrap();
    let now = one.version(&row.id).await.unwrap().unwrap();
    let added = now.words.as_str().strip_prefix(row.words.as_str()).unwrap();
    let count = |letter| added.chars().filter(|one| *one == letter).count();
    assert_eq!((count('a'), count('b')), (50, 50));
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
    // What crashes of processes with our number left, whatever attempt this one is.
    for attempt in 0..1000 {
        let left = format!("ledger.sqlite.new-{}-{attempt}", std::process::id());
        fs::write(folder.path().join(format!("{left}-journal")), "half").unwrap();
        fs::write(folder.path().join(left), "half a file").unwrap();
    }
    let ledger = SqliteLedger::open(&path).await.unwrap();
    ledger.save_machine(&a_machine("one")).await.unwrap();
    // It has used one of the names and tidied up after itself. The others are not its business.
    assert_eq!(names(&folder).len(), 1 + 2 * 999);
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

/// Every file of a folder with its content.
fn content(folder: &TempDir) -> Vec<(String, Vec<u8>)> {
    let file = |name: String| (name.clone(), fs::read(folder.path().join(name)).unwrap());
    names(folder).into_iter().map(file).collect()
}

/// The files as a crash in the middle of this write leaves them: some pages are written already, and
/// the journal can undo them. Nobody holds a lock on the copy.
fn interrupted(path: &Path, write: &str) -> (TempDir, PathBuf) {
    let mut writer = Connection::open(path).unwrap();
    let running = writer.transaction().unwrap();
    assert_eq!(running.execute(write, []).unwrap(), 1);
    running.cache_flush().unwrap();
    let (folder, copy) = place();
    for ending in ["", "-journal", "-wal", "-shm"] {
        let from = format!("{}{ending}", path.display());
        if Path::new(&from).exists() {
            fs::copy(from, format!("{}{ending}", copy.display())).unwrap();
        }
    }
    (folder, copy)
}

fn run<T>(future: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    runtime.unwrap().block_on(future)
}

#[test]
fn two_opens_at_once_make_one_whole_ledger() {
    for _ in 0..50 {
        let (folder, path) = place();
        let start = std::sync::Barrier::new(2);
        let open = |id: &'static str| {
            let (path, start) = (&path, &start);
            move || {
                start.wait();
                run(async {
                    let ledger = SqliteLedger::open(path).await?;
                    ledger.save_machine(&a_machine(id)).await.unwrap();
                    Ok::<_, OpenError>(ledger)
                })
            }
        };
        let (one, two) = std::thread::scope(|threads| {
            let (one, two) = (threads.spawn(open("one")), threads.spawn(open("two")));
            (one.join().unwrap(), two.join().unwrap())
        });
        two.unwrap();
        let machines = run(one.unwrap().machines());
        assert_eq!(machines.unwrap().len(), 2);
        assert_eq!(names(&folder), ["ledger.sqlite"]);
    }
}

#[tokio::test]
async fn an_interrupted_write_of_our_own_is_undone() {
    let (_folder, path) = place();
    drop(seeded(&path).await);
    let (folder, path) = interrupted(&path, "UPDATE machines SET state = 'gone' WHERE id = 'bad'");
    assert_eq!(names(&folder), ["ledger.sqlite", "ledger.sqlite-journal"]);
    let ledger = SqliteLedger::open(&path).await.unwrap();
    let both = vec![a_machine("bad"), a_machine("good")];
    assert_eq!(ledger.machines().await, Ok(both));
    assert_eq!(names(&folder), ["ledger.sqlite"]);
}

/// SQLite undoes an interrupted write as soon as a writer opens the file, whoever's file it is.
#[tokio::test]
async fn a_refused_file_and_what_lies_beside_it_stay_as_they_are() {
    let other = "CREATE TABLE notes (text TEXT); INSERT INTO notes VALUES ('before');";
    let write = "UPDATE notes SET text = 'after'";
    for setup in [
        "PRAGMA user_version = 0",
        "PRAGMA user_version = 1",
        "PRAGMA user_version = 2",
        "PRAGMA user_version = 3",
        "PRAGMA user_version = 3; PRAGMA journal_mode = WAL",
    ] {
        let (_folder, path) = place();
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(&format!("{other} {setup}")).unwrap();
        let (folder, copy) = interrupted(&path, write);
        let before = content(&folder);
        assert!(before.len() > 1, "{setup}: there is nothing beside it");
        SqliteLedger::open(&copy).await.unwrap_err();
        assert!(content(&folder) == before, "{setup}: {:?}", names(&folder));

        // The same, closed properly.
        drop(raw);
        let (folder, copy) = place();
        fs::copy(&path, &copy).unwrap();
        let before = content(&folder);
        SqliteLedger::open(&copy).await.unwrap_err();
        assert!(content(&folder) == before, "{setup}: {:?}", names(&folder));
    }
}

#[tokio::test]
async fn a_damaged_ledger_with_an_interrupted_write_stays_as_it_is() {
    let (_folder, path) = place();
    drop(seeded(&path).await);
    let raw = Connection::open(&path).unwrap();
    let page = "SELECT (rootpage - 1) * (SELECT page_size FROM pragma_page_size)
        FROM sqlite_schema WHERE name = 'operations'";
    let page: u32 = raw.query_row(page, [], |row| row.get(0)).unwrap();
    let (folder, path) = interrupted(&path, "UPDATE machines SET state = 'gone' WHERE id = 'bad'");
    // The journal does not hold this page, so undoing the write does not repair it.
    let mut bytes = fs::read(&path).unwrap();
    bytes[page as usize] = 0xff;
    fs::write(&path, bytes).unwrap();
    let before = content(&folder);
    let opened = SqliteLedger::open(&path).await;
    assert!(
        matches!(opened, Err(OpenError::Damaged { .. })),
        "{opened:?}"
    );
    assert!(content(&folder) == before, "{:?}", names(&folder));
}

fn nested(levels: usize) -> serde_json::Value {
    (0..levels).fold(json!(1), |inside, _| json!([inside]))
}

/// The JSON reader stops at 128 levels, and the writer does not.
#[tokio::test]
async fn what_could_not_be_read_again_is_not_stored() {
    let (_folder, path) = place();
    let ledger = SqliteLedger::open(&path).await.unwrap();
    let mut plan = a_plan("deep");
    plan.input = nested(200);
    let added = ledger.add_operation(&plan).await;
    assert!(
        matches!(added, Err(LedgerError::Failed { .. })),
        "{added:?}"
    );
    assert_eq!(ledger.operation(&plan.id).await, Ok(None));

    plan.input = nested(100);
    ledger.add_operation(&plan).await.unwrap();
    let made = StepState::Done(nested(200));
    let set = ledger.set_step(&plan.id, 0, &made).await;
    assert!(matches!(set, Err(LedgerError::Failed { .. })), "{set:?}");
    assert_eq!(ledger.open_operations().await, Ok(vec![plan]));
}

#[tokio::test]
async fn a_number_comes_back_as_it_was() {
    let (_folder, path) = place();
    let ledger = SqliteLedger::open(&path).await.unwrap();
    let mut plan = a_plan("numbers");
    plan.input = json!([51.248178375505404, 1e17, 5e-324, u64::MAX, i64::MIN, 0.1]);
    ledger.add_operation(&plan).await.unwrap();
    assert_eq!(ledger.operation(&plan.id).await, Ok(Some(plan)));
}

/// The file as the program before this one left it: without shared wishes.
async fn in_format_1(path: &Path) {
    let ledger = seeded(path).await;
    let row = VersionRecord {
        sharing: Sharing::WaitingForOwner,
        ..built("steps")
    };
    ledger.save_version(&row).await.unwrap();
    drop(ledger);
    let raw = Connection::open(path).unwrap();
    raw.execute_batch("DROP TABLE IF EXISTS shared_wishes; PRAGMA user_version = 1")
        .unwrap();
}

fn format(path: &Path) -> u32 {
    let raw = Connection::open(path).unwrap();
    raw.pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

#[tokio::test]
async fn a_ledger_in_format_1_keeps_its_rows_and_can_share() {
    let (folder, path) = place();
    in_format_1(&path).await;
    for _ in 0..2 {
        let ledger = SqliteLedger::open(&path).await.unwrap();
        assert_eq!(ledger.shared_wishes().await, Ok(vec![]));
        let both = vec![a_machine("bad"), a_machine("good")];
        assert_eq!(ledger.machines().await, Ok(both));
        let row = ledger.version(&version("steps")).await.unwrap().unwrap();
        assert_eq!(row.sharing, Sharing::WaitingForOwner);
        drop(ledger);
        assert_eq!(format(&path), 2);
        assert_eq!(names(&folder), ["ledger.sqlite"]);
    }
}

/// Its program may have been killed in the middle of a write. That one has to find everything as it was.
#[tokio::test]
async fn without_an_upgrade_a_ledger_in_format_1_and_its_journal_stay_as_they_are() {
    let (_folder, path) = place();
    in_format_1(&path).await;
    let (folder, path) = interrupted(&path, "UPDATE machines SET state = 'gone' WHERE id = 'bad'");
    assert_eq!(names(&folder), ["ledger.sqlite", "ledger.sqlite-journal"]);
    let before = content(&folder);
    let opened = SqliteLedger::open_without_upgrade(&path).await;
    let old = OpenError::OldFormat {
        found: 1,
        supported: 2,
    };
    assert_eq!(opened.err(), Some(old));
    assert!(content(&folder) == before, "{:?}", names(&folder));
}

/// It is for evidence.
#[tokio::test]
async fn opened_to_read_nothing_is_made_or_changed() {
    let (folder, path) = place();
    let opened = SqliteLedger::open_to_read(&path).await;
    assert!(matches!(opened, Err(OpenError::Io { .. })), "{opened:?}");
    assert_eq!(names(&folder), [""; 0]);

    in_format_1(&path).await;
    let before = content(&folder);
    let ledger = SqliteLedger::open_to_read(&path).await.unwrap();
    let both = vec![a_machine("bad"), a_machine("good")];
    assert_eq!(ledger.machines().await, Ok(both));
    ledger.save_machine(&a_machine("new")).await.unwrap_err();
    drop(ledger);
    assert!(content(&folder) == before, "{:?}", names(&folder));

    let (folder, path) = interrupted(&path, "UPDATE machines SET state = 'gone' WHERE id = 'bad'");
    let before = content(&folder);
    SqliteLedger::open_to_read(&path).await.unwrap_err();
    assert!(content(&folder) == before, "{:?}", names(&folder));
}

/// Two programs can start at the same moment. Neither may find a half-changed file.
#[test]
fn two_opens_at_once_bring_a_ledger_to_format_2() {
    for _ in 0..20 {
        let (_folder, path) = place();
        run(in_format_1(&path));
        let start = std::sync::Barrier::new(2);
        let open = || {
            start.wait();
            run(async {
                SqliteLedger::open(&path)
                    .await?
                    .shared_wishes()
                    .await
                    .map_err(io)
            })
        };
        let (one, two) = std::thread::scope(|threads| {
            let (one, two) = (threads.spawn(open), threads.spawn(open));
            (one.join().unwrap(), two.join().unwrap())
        });
        assert_eq!((one, two), (Ok(vec![]), Ok(vec![])));
        assert_eq!(format(&path), 2);
    }
}

fn io(error: LedgerError) -> OpenError {
    let why = error.to_string();
    OpenError::Io { why }
}
