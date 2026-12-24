//! Contract 2 and the change to its data, where only a real Postgres can prove it.

use crate::support::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::task::JoinHandle;
use tokio_postgres::Client;
use tokio_postgres::error::SqlState;
use yours_adapter_postgres::v1::Postgres;
use yours_core::formats::class_app_v1::{ExtraRef, Read, Write};
use yours_core::formats::class_app_v2 as v2;
use yours_core::ids::ClassId;
use yours_core::ports::live::{
    AccessChange, DataError, Gate, LiveStore, ReleaseState, Saved, StoreError,
};
use yours_core::serves::World;
use yours_core::text::Text;
use yours_core::time::TextTime;
use yours_testkit::build::{
    Visitor, at, contract_2, epoch, person, put, row, school_time, step, wish,
};

const COMMIT_LOCK: i64 = 92001;
const SAVE_LOCK: i64 = 92002;
const ASSIGNMENTS: Read = Read::Assignments { class: None };

#[tokio::test]
async fn both_contracts_pass_the_suite() {
    yours_testkit::suite::contracts::run(async || Case::new().await.suite().await).await;
}

/// What `teacher-1` sees through contract 1.
async fn assignments(store: &Postgres) -> Result<Value, DataError> {
    let teacher = Visitor::new("teacher-1");
    let from = teacher.arrive();
    store.read(&from, &ASSIGNMENTS, teacher.now).await
}

async fn migrate(store: &Postgres) -> Result<(), StoreError> {
    store.migrate(&World::Live, &[contract_2()]).await
}

/// On the data of release 2, with the gate open.
async fn changed() -> (Case, Arc<Postgres>) {
    let case = Case::new().await;
    let store = case.adapter("change").await;
    migrate(&store).await.unwrap();
    (case, store)
}

/// Values that a change could spoil: odd texts, small records, a running trial, an old answer, a session,
/// a job, and a few thousand rows. The messages are older than 24 hours, because their sender saves one more.
async fn fill(case: &Case, store: &Postgres) {
    let sql = case.raw("fill").await;
    sql.batch_execute(
        r#"INSERT INTO assignments (class, title, instructions, deadline, created_by, created_at)
           SELECT 'class-of-nobody', E' deadline "\\ é \n' || n, '', '9999-12-31T23:59:59Z', 'teacher-2',
                  '0001-01-01T00:00:00Z' FROM generate_series(1, 2000) n;
           INSERT INTO messages ("from", "to", about_pupil, text, sent_at)
           SELECT 'teacher-1', 'pupil-1', 'pupil-1', E'teacher_only\t' || n, '2026-12-20T12:00:00Z'
           FROM generate_series(1, 2000) n;
           INSERT INTO messages ("from", "to", about_pupil, text, sent_at)
           VALUES ('nobody-now', 'gone', 'gone too', '', '2026-12-23T12:00:00Z');
           INSERT INTO trial_extras (family, person, key, epoch, value)
           VALUES ('family-steps', 'pupil-1', 'a', 2, 'null'), ('family-steps', 'pupil-1', 'b', 2, NULL);
           INSERT INTO sessions VALUES ('a-session', 'pupil-1', 1);
           INSERT INTO jobs (id, kind, input) VALUES ('a-job', 'a kind', '{"deadline": null}');"#,
    )
    .await
    .unwrap();
    let who = Visitor::new("teacher-1");
    let write = hello("teacher-1").in_v1();
    let saved = store.save(&who.arrive(), step(1), &write, who.now).await;
    assert!(matches!(saved, Ok(Saved::Now(_))), "{saved:?}");
}

type Rows = BTreeMap<String, Vec<Value>>;

/// Every row of every table, except the list of changes itself.
async fn all_rows(sql: &Client) -> Rows {
    let tables = "SELECT tablename::text FROM pg_tables
                  WHERE schemaname = 'public' AND tablename <> 'migrations'";
    let mut all = Rows::new();
    for table in sql.query(tables, &[]).await.unwrap() {
        let name: String = table.get(0);
        let rows = format!("SELECT to_jsonb(t) FROM {name} t ORDER BY to_jsonb(t)::text");
        let rows = sql.query(&rows, &[]).await.unwrap();
        all.insert(name, rows.iter().map(|row| row.get(0)).collect());
    }
    assert!(all.len() >= 13, "{:?}", all.keys());
    all
}

fn after_the_change(mut rows: Rows) -> Rows {
    for row in rows.get_mut("assignments").unwrap() {
        let fields = row.as_object_mut().unwrap();
        let time = fields.remove("deadline").unwrap();
        fields.insert("due_at".to_owned(), time);
    }
    for row in rows.get_mut("messages").unwrap() {
        row["teacher_only"] = false.into();
    }
    for rows in rows.values_mut() {
        rows.sort_by_key(Value::to_string);
    }
    rows
}

async fn rows_in_order(sql: &Client) -> Rows {
    let mut rows = all_rows(sql).await;
    for rows in rows.values_mut() {
        rows.sort_by_key(Value::to_string);
    }
    rows
}

/// Compared by table, so that a failure does not print thousands of rows.
fn assert_same(now: &Rows, expected: &Rows) {
    assert!(now.keys().eq(expected.keys()));
    for (table, rows) in now {
        assert_eq!(rows.len(), expected[table].len(), "{table}");
        for (now, expected) in rows.iter().zip(&expected[table]) {
            assert_eq!(now, expected, "{table}");
        }
    }
}

#[tokio::test]
async fn the_change_keeps_every_row_of_every_table() {
    let case = Case::new().await;
    let store = case.adapter("change").await;
    fill(&case, &store).await;
    store.close_gate(&World::Live).await.unwrap();
    let sql = case.raw("inspect").await;
    let before = all_rows(&sql).await;
    migrate(&store).await.unwrap();
    let expected = after_the_change(before);
    assert_same(&rows_in_order(&sql).await, &expected);

    // Made a second time, it says so and changes nothing.
    let again = migrate(&store).await;
    assert!(
        matches!(again, Err(StoreError::Refused { .. })),
        "{again:?}"
    );
    assert_same(&rows_in_order(&sql).await, &expected);
    assert_eq!(store.gate(&World::Live).await, Ok(Gate::Closed));
}

/// Where the change is when the database crashes.
#[derive(Debug, Clone, Copy)]
enum At {
    /// Before it could touch this table.
    Table(&'static str),
    /// All of it is done, and nothing is durable yet.
    Commit,
}

/// Runs the change up to there. The client holds it.
async fn stopped_at(case: &Case, place: At) -> (Client, JoinHandle<Result<(), StoreError>>) {
    let blocker = case.raw("holder").await;
    let holder = match place {
        At::Table(table) => {
            let lock = format!("BEGIN; LOCK TABLE {table} IN ACCESS SHARE MODE");
            blocker.batch_execute(&lock).await.unwrap();
            let pid = blocker.query_one("SELECT pg_backend_pid()", &[]).await;
            pid.unwrap().get(0)
        }
        At::Commit => {
            let trigger = format!(
                "CREATE TABLE migrations (id text PRIMARY KEY, sha256 text NOT NULL);
                 ALTER TABLE migrations OWNER TO vx_live;
                 CREATE FUNCTION vx_pause() RETURNS trigger LANGUAGE plpgsql AS $$
                 BEGIN PERFORM pg_advisory_xact_lock({COMMIT_LOCK}); RETURN NEW; END $$;
                 CREATE CONSTRAINT TRIGGER vx_pause AFTER INSERT ON migrations
                 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION vx_pause()"
            );
            blocker.batch_execute(&trigger).await.unwrap();
            hold(&blocker, COMMIT_LOCK).await
        }
    };
    let store = case.adapter("changing").await;
    let mut change = tokio::spawn(async move { migrate(&store).await });
    // Not the connection that holds the lock: it must not see its own transaction's view.
    let observer = case.raw("observer").await;
    let (_, blockers) = waiting(&observer, "changing", &mut change).await;
    assert!(blockers.contains(&holder), "{place:?}");
    (blocker, change)
}

async fn a_crash_leaves_the_old_data(place: At) {
    let case = Case::new().await;
    let store = case.adapter("before").await;
    fill(&case, &store).await;
    store.close_gate(&World::Live).await.unwrap();
    let before = all_rows(&case.raw("inspect").await).await;
    let list = assignments(&store).await.unwrap();

    let (blocker, change) = stopped_at(&case, place).await;
    crash_postgres();
    drop(blocker);
    let failed = change.await.unwrap();
    match place {
        At::Table(_) => assert!(failed.is_err(), "{failed:?}"),
        // Nobody can know it from this side of the connection.
        At::Commit => assert!(
            matches!(failed, Err(StoreError::Unknown { .. })),
            "{failed:?}"
        ),
    }

    let sql = case.raw("inspect").await;
    assert_same(&all_rows(&sql).await, &before);
    let store = case.adapter("restarted").await;
    assert_eq!(assignments(&store).await, Ok(list));
    assert_eq!(store.gate(&World::Live).await, Ok(Gate::Closed));

    migrate(&store).await.unwrap();
    assert_same(&rows_in_order(&sql).await, &after_the_change(before));
}

#[tokio::test]
async fn a_crash_before_the_first_table_leaves_the_old_data() {
    a_crash_leaves_the_old_data(At::Table("assignments")).await;
}
#[tokio::test]
async fn a_crash_between_the_tables_leaves_the_old_data() {
    a_crash_leaves_the_old_data(At::Table("messages")).await;
}
#[tokio::test]
async fn a_crash_in_the_commit_leaves_the_old_data() {
    a_crash_leaves_the_old_data(At::Commit).await;
}

/// It may fail, and a failure is typed. It may not be an empty list or one with other fields.
#[tokio::test]
async fn a_read_that_meets_the_change_is_right_or_fails() {
    let case = Case::new().await;
    let store = case.adapter("before").await;
    let right = assignments(&store).await.unwrap();
    let (blocker, change) = stopped_at(&case, At::Commit).await;
    let reader = case.adapter("reading").await;
    let mut reading = tokio::spawn(async move { assignments(&reader).await });
    waiting(&case.raw("watch").await, "reading", &mut reading).await;
    release(&blocker, COMMIT_LOCK).await;
    change.await.unwrap().unwrap();
    match reading.await.unwrap() {
        Ok(list) => assert_eq!(list, right),
        Err(error) => assert!(matches!(error, DataError::Store(_)), "{error:?}"),
    }
    assert_eq!(assignments(&store).await, Ok(right));
}

fn hello(from: &str) -> v2::Write {
    let to = if from == "pupil-1" {
        "teacher-1"
    } else {
        "pupil-1"
    };
    v2::Write::CreateMessage(v2::NewMessage {
        to: person(to),
        about_pupil: person("pupil-1"),
        text: Text::new("Hello").unwrap(),
        teacher_only: false,
    })
}

type Saving = JoinHandle<Result<Saved, DataError>>;

fn save_v1(store: Arc<Postgres>) -> Saving {
    let who = Visitor::new("pupil-1");
    let write = hello("pupil-1").in_v1();
    tokio::spawn(async move { store.save(&who.arrive(), step(1), &write, who.now).await })
}

fn save_v2(store: Arc<Postgres>) -> Saving {
    let who = Visitor::new("pupil-1");
    let write = hello("pupil-1");
    tokio::spawn(async move { store.save_v2(&who.arrive(), step(1), &write, who.now).await })
}

/// The second click comes through the other contract while the first save still runs.
#[tokio::test]
async fn one_save_at_once_through_both_contracts_counts_once() {
    for (first, second) in [
        (save_v1 as fn(_) -> _, save_v2 as fn(_) -> _),
        (save_v2 as fn(_) -> _, save_v1 as fn(_) -> _),
    ] {
        let (case, _) = changed().await;
        let blocker = case.raw("holder").await;
        pause_in(&blocker, "messages", SAVE_LOCK, false).await;
        hold(&blocker, SAVE_LOCK).await;
        let mut saving: Saving = first(case.adapter("first").await);
        let (writer, _) = waiting(&blocker, "first", &mut saving).await;
        let mut other: Saving = second(case.adapter("second").await);
        let (_, blockers) = waiting(&blocker, "second", &mut other).await;
        assert!(blockers.contains(&writer), "it waits for the first one");
        release(&blocker, SAVE_LOCK).await;
        assert!(matches!(saving.await.unwrap(), Ok(Saved::Now(_))));
        assert_eq!(other.await.unwrap(), Err(DataError::OtherContent));
        let count = "SELECT count(*) FROM messages WHERE text = 'Hello'";
        let count = blocker.query_one(count, &[]).await.unwrap();
        assert_eq!(count.get::<_, i64>(0), 1);
    }
}

/// The database itself refuses a row that doesn't say who may read it, or that says it wrongly.
#[tokio::test]
async fn a_message_has_to_say_who_may_read_it() {
    let (case, _) = changed().await;
    let sql = case.raw("insert").await;
    let insert = |more: &str, value: &str| {
        format!(
            r#"INSERT INTO messages ("from", "to", about_pupil, text, sent_at{more})
               VALUES ('teacher-1', 'pupil-1', 'pupil-1', 'Hello', '2026-12-23T12:00:00Z'{value})"#
        )
    };
    for (insert, why) in [
        (insert("", ""), SqlState::NOT_NULL_VIOLATION),
        (
            insert(", teacher_only", ", NULL"),
            SqlState::NOT_NULL_VIOLATION,
        ),
        (
            insert(", teacher_only", ", true"),
            SqlState::CHECK_VIOLATION,
        ),
    ] {
        let refused = sql.batch_execute(&insert).await.unwrap_err();
        assert_eq!(refused.code(), Some(&why), "{insert}");
    }
    let good = insert(", teacher_only", ", false");
    sql.batch_execute(&good).await.unwrap();
}

/// The hash of the text that `contracts/save` describes, with the contract and the names of release 2.
/// The hashes were made with Python's `hashlib`, not with our code.
#[tokio::test]
async fn the_fingerprint_names_the_contract_and_its_operation() {
    let (case, store) = changed().await;
    let change = AccessChange::MoveTo(wish("steps"));
    let pupil = person("pupil-1");
    let moved = store.change_access(&World::Live, &pupil, &change, school_time());
    moved.await.unwrap();
    let ana = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    let teacher = Visitor::new("teacher-1");
    let value = json!({ "é": "line\n", "a": [1, true, null] });
    let Write::PutExtra(at_key, value) = put("family-steps", "canonical", value) else {
        unreachable!("it is a small record")
    };
    let key: ExtraRef = at_key;
    let task = v2::NewAssignment {
        class: ClassId::new("class-7a").unwrap(),
        title: Text::new("A new task").unwrap(),
        instructions: Text::new("Write one sentence.").unwrap(),
        due_at: TextTime(at(1_798_113_600)),
    };
    let secret = v2::NewMessage {
        to: person("teacher-1"),
        about_pupil: person("pupil-1"),
        text: Text::new("Hello").unwrap(),
        teacher_only: true,
    };
    let work = v2::NewSubmission {
        assignment: row(5),
        work: Text::new("My work").unwrap(),
    };
    let sql = case.raw("inspect").await;
    for (number, who, write, status, expected) in [
        (
            1,
            &ana,
            v2::Write::PutExtra(key.clone(), value),
            200,
            "21b7d427df3129727a9aab1c2a7c9d24f0de1cdf9210f32b44475b032dfb66d2",
        ),
        (
            2,
            &teacher,
            v2::Write::ScheduleAssignment(task),
            201,
            "1ec0a5239dc254c83307793b8f7c0df67e6f567abf504d3ceb7573b263113c4a",
        ),
        (
            3,
            &ana,
            v2::Write::CreateMessage(secret),
            201,
            "e780a0088d58ab1ccbd7e81af36cda70b4d4530d881dc6adeb2a8bc8aef443cb",
        ),
        (
            4,
            &ana,
            v2::Write::CreateSubmission(work),
            201,
            "bf64c0131cad5c04fc3e9a5bdffb4bd43c753f6a1755a5d483fa4bee6a97c11f",
        ),
        (
            5,
            &ana,
            v2::Write::DeleteExtra(key.clone()),
            204,
            "0e5091cd5597ad0af72faed1a81ff05082d9b84e0c5ccbf9790b25e9f576a544",
        ),
    ] {
        let from = who.arrive();
        let saved = store.save_v2(&from, step(number), &write, who.now);
        let Ok(Saved::Now(answer)) = saved.await else {
            panic!("not saved: {write:?}")
        };
        let number = i32::from(number);
        let kept = "SELECT fingerprint, status, answer FROM applied_requests WHERE step = $1";
        let kept = sql.query_one(kept, &[&number]).await.unwrap();
        assert_eq!(kept.get::<_, String>(0), expected, "{write:?}");
        assert_eq!(kept.get::<_, i32>(1), status, "{write:?}");
        assert_eq!(kept.get::<_, Value>(2), answer, "{write:?}");
    }
}
