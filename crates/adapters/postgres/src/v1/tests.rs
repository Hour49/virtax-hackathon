//! What tests/ does not reach. The ignored tests need the container of tests/run-postgres.sh:
//!
//! `VX_PG_PORT=<port> cargo test -p yours-adapter-postgres --lib -- --ignored`

use super::migrate::SCHEMA;
use super::pool::Pool;
use super::*;
use crate::v2;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::task::JoinHandle;
use tokio_postgres::{Client, NoTls};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::NewMessage;
use yours_core::ids::{Hash, TestWorldId};
use yours_core::text::Text;
use yours_testkit::build::{
    Visitor, epoch, extra, operation, person, put, release, school_time, step, version, wish,
};

#[path = "../../tests/support/locks.rs"]
#[allow(dead_code)]
mod locks;
use locks::{hold, pause_in, waiting};

const LOCK: i64 = 92_001;
static NEXT: AtomicUsize = AtomicUsize::new(0);

pub async fn connect(settings: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(settings, NoTls).await.unwrap();
    tokio::spawn(connection);
    client
}

/// A new, empty database.
pub async fn database() -> String {
    let port = std::env::var("VX_PG_PORT").expect("start the container of run-postgres.sh first");
    let server = format!("host=127.0.0.1 port={port} user=postgres");
    let number = NEXT.fetch_add(1, Ordering::SeqCst);
    let name = format!("vx_own_{}_{number}", std::process::id());
    let admin = connect(&server).await;
    let create = format!("CREATE DATABASE {name}");
    admin.batch_execute(&create).await.unwrap();
    format!("{server} dbname={name}")
}

async fn adapter(settings: &str, name: &str) -> Arc<Postgres> {
    let settings = Secret::new(format!("{settings} application_name={name}"));
    let adapter = Postgres::connect(vec![(World::Live, settings)]).await;
    Arc::new(adapter.unwrap())
}

fn migration(id: &str, sql: &str) -> Migration {
    let hash = Hash::of(sql.as_bytes());
    let fields = json!({ "id": id, "path": "migrations/001.sql", "sha256": hash });
    serde_json::from_value(fields).unwrap()
}

/// The database after the first release's migration, with one class.
async fn school() -> (String, Client) {
    let settings = database().await;
    let first = [migration("first", SCHEMA)];
    let adapter = adapter(&settings, "migrate").await;
    adapter.migrate(&World::Live, &first).await.unwrap();
    let sql = connect(&settings).await;
    let people = "INSERT INTO people VALUES
            ('teacher-1', 'Tom', 'teacher', ''), ('pupil-1', 'Ana', 'pupil', '');
        INSERT INTO classes VALUES ('class-7a', '7a', '{teacher-1}', '{pupil-1}');
        INSERT INTO access (person, version, epoch, last_epoch)
            SELECT id, 'main', 1, 1 FROM people";
    sql.batch_execute(people).await.unwrap();
    (settings, sql)
}

fn message(text: &str) -> Write {
    Write::CreateMessage(NewMessage {
        to: person("teacher-1"),
        about_pupil: person("pupil-1"),
        text: Text::new(text).unwrap(),
    })
}

async fn send(store: &Postgres, form: &str, write: &Write) -> Result<Saved, DataError> {
    let from = Visitor::new("pupil-1").sends(form).arrive();
    store.save(&from, step(1), write, school_time()).await
}

fn sending(store: Arc<Postgres>) -> JoinHandle<Result<Saved, DataError>> {
    tokio::spawn(async move { send(&store, "a form", &message("Hello")).await })
}

pub async fn count(sql: &Client, query: &str) -> i64 {
    sql.query_one(query, &[]).await.unwrap().get(0)
}

pub const MESSAGES: &str = "SELECT count(*) FROM messages";

/// Stops every save of a message inside its commit.
async fn stop_in_commit(sql: &Client) {
    let trigger = format!(
        "CREATE FUNCTION stop() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock({LOCK}); RETURN NEW; END $$;
         CREATE CONSTRAINT TRIGGER stop AFTER INSERT ON messages
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION stop()"
    );
    sql.batch_execute(&trigger).await.unwrap();
}

#[tokio::test]
async fn two_worlds_never_share_a_database() {
    let test = World::Test(TestWorldId::new("test-1").unwrap());
    let settings = |rest: &str| Secret::new(format!("host=127.0.0.1 port=1 {rest}"));
    for (world, rest) in [
        (&test, "user=other dbname=app"),
        (&World::Live, "user=app dbname=second"),
    ] {
        let both = vec![
            (World::Live, settings("user=app dbname=app")),
            (world.clone(), settings(rest)),
        ];
        // Port 1 answers nobody: it must not even try.
        let Err(StoreError::Failed { why }) = Postgres::connect(both).await else {
            panic!("connected")
        };
        assert!(!why.starts_with("connect"), "{why}");
    }
}

#[test]
fn a_wrong_setting_is_not_repeated_in_the_error() {
    let settings = Secret::new("host=db password=hunter2 hunter3".to_owned());
    let error = Pool::new(&settings).err().unwrap();
    assert!(!format!("{error:?}").contains("hunter"), "{error:?}");
}

/// Tables, columns, keys and first rows.
async fn shape(sql: &Client) -> Vec<String> {
    let query = "
        SELECT concat_ws(' ', table_name, column_name, data_type, is_nullable, column_default,
                         is_identity, identity_generation)
        FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name <> 'migrations'
        UNION ALL
        SELECT concat_ws(' ', conrelid::regclass, pg_get_constraintdef(oid))
        FROM pg_constraint
        WHERE connamespace = 'public'::regnamespace AND conrelid::regclass::text <> 'migrations'
        UNION ALL SELECT release::text FROM release
        UNION ALL SELECT gate::text FROM gate
        ORDER BY 1";
    let rows = sql.query(query, &[]).await.unwrap();
    rows.iter().map(|row| row.get(0)).collect()
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn the_first_migration_makes_the_tables_that_the_tests_use() {
    let (_, ours) = school().await;
    let fixture = connect(&database().await).await;
    let sql = include_str!("../../tests/fixture.sql");
    fixture.batch_execute(sql).await.unwrap();
    let expected = shape(&fixture).await;
    assert!(expected.len() > 50, "{expected:?}");
    assert_eq!(shape(&ours).await, expected);
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_migration_runs_once_and_only_if_we_have_its_sql() {
    let settings = database().await;
    let (store, live) = (adapter(&settings, "migrate").await, World::Live);
    let sql = connect(&settings).await;
    let tables = "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'";

    // The unknown one is second, and still nothing has run.
    let first = migration("first", SCHEMA);
    let unknown = [first.clone(), migration("other", "DROP TABLE people")];
    let refused = store.migrate(&live, &unknown).await;
    assert!(matches!(refused, Err(StoreError::Refused { .. })));
    assert_eq!(count(&sql, tables).await, 0);

    store
        .migrate(&live, std::slice::from_ref(&first))
        .await
        .unwrap();
    let now = store.live(&live).await.unwrap();
    assert_eq!((now.release, now.last_switch), (release("release-1"), None));
    assert_eq!(store.gate(&live).await, Ok(Gate::Open));

    let again = store.migrate(&live, &[first]).await;
    assert!(matches!(again, Err(StoreError::Refused { why }) if why.contains("23505")));
}

/// The first says nothing about the release. The second is the fault of the release, however often it
/// comes.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_change_whose_connection_is_cut_off_has_failed_and_a_wrong_one_is_refused() {
    let live = World::Live;
    let change = [migration(v2::CHANGE_ID, v2::CHANGE)];
    let changed = "SELECT count(*) FROM pg_attribute WHERE attname = 'due_at'";
    let (settings, sql) = school().await;

    // It waits for this table, and then its connection is ended.
    sql.batch_execute("BEGIN; LOCK TABLE assignments")
        .await
        .unwrap();
    let store = adapter(&settings, "cut-off").await;
    let mut changing = {
        let (store, change) = (store.clone(), change.clone());
        tokio::spawn(async move { store.migrate(&World::Live, &change).await })
    };
    let observer = connect(&settings).await;
    let (backend, _) = waiting(&observer, "cut-off", &mut changing).await;
    let end = "SELECT pg_terminate_backend($1)";
    observer.query_one(end, &[&backend]).await.unwrap();
    let cut_off = changing.await.unwrap();
    assert!(
        matches!(cut_off, Err(StoreError::Failed { .. })),
        "{cut_off:?}"
    );
    sql.batch_execute("ROLLBACK").await.unwrap();
    assert_eq!(count(&sql, changed).await, 0);

    // The same change is fine, so it was not its fault.
    assert_eq!(store.migrate(&live, &change).await, Ok(()));
    assert_eq!(count(&sql, changed).await, 1);

    // There is no table that it could change.
    let empty = adapter(&database().await, "wrong").await;
    for _ in 0..2 {
        let wrong = empty.migrate(&live, &change).await;
        assert!(
            matches!(&wrong, Err(StoreError::Refused { why }) if why.contains("42P01")),
            "{wrong:?}"
        );
    }
}

/// Nobody answers at all. That says nothing about the change either.
#[tokio::test]
async fn a_change_that_reaches_no_database_has_failed() {
    // Port 1 answers nobody.
    let settings = Secret::new("host=127.0.0.1 port=1 user=app".to_owned());
    let pool = Arc::new(Pool::new(&settings).unwrap());
    let change = [migration(v2::CHANGE_ID, v2::CHANGE)];
    let failed = migrate::migrate(&pool, None, &change).await;
    assert!(
        matches!(failed, Err(StoreError::Failed { .. })),
        "{failed:?}"
    );
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_copy_of_the_database_holds_no_key_that_opens_a_session() {
    let (settings, sql) = school().await;
    let store = adapter(&settings, "sessions").await;
    let session = Session {
        key: Secret::new("what-the-cookie-holds".to_owned()),
        person: person("pupil-1"),
        until: school_time().plus(60),
    };
    store.add_session(&session).await.unwrap();
    let query = "SELECT key, sessions::text FROM sessions";
    let row = sql.query_one(query, &[]).await.unwrap();
    let (stored, all): (String, String) = (row.get(0), row.get(1));
    assert!(!all.contains(session.key.expose()), "{all}");
    let found = store.session(&Secret::new(stored), school_time()).await;
    assert!(found.unwrap().is_none());
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_save_whose_commit_is_cut_off_is_unknown_and_can_be_sent_again() {
    let (settings, sql) = school().await;
    stop_in_commit(&sql).await;
    hold(&sql, LOCK).await;
    let store = adapter(&settings, "cut-off").await;
    let mut saving = sending(store.clone());
    let (backend, _) = waiting(&sql, "cut-off", &mut saving).await;
    let end = "SELECT pg_terminate_backend($1)";
    sql.query_one(end, &[&backend]).await.unwrap();
    let lost = saving.await.unwrap();
    assert!(
        matches!(lost, Err(DataError::Store(StoreError::Unknown { .. }))),
        "{lost:?}"
    );
    locks::release(&sql, LOCK).await;
    let again = sending(store).await.unwrap();
    assert!(matches!(again, Ok(Saved::Now(_))), "{again:?}");
    assert_eq!(count(&sql, MESSAGES).await, 1);
}

/// With a stopped clock, tokio jumps to the time limit as soon as nothing else can happen.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_commit_without_an_answer_in_time_is_unknown_and_may_still_land() {
    let (settings, sql) = school().await;
    stop_in_commit(&sql).await;
    hold(&sql, LOCK).await;
    let mut saving = sending(adapter(&settings, "slow-commit").await);
    waiting(&sql, "slow-commit", &mut saving).await;
    tokio::time::pause();
    let lost = saving.await.unwrap();
    tokio::time::resume();
    assert!(
        matches!(lost, Err(DataError::Store(StoreError::Unknown { .. }))),
        "{lost:?}"
    );

    // The same save waits for the first one, which lands now.
    let mut again = sending(adapter(&settings, "again").await);
    waiting(&sql, "again", &mut again).await;
    locks::release(&sql, LOCK).await;
    assert!(matches!(again.await.unwrap(), Ok(Saved::Before(_))));
    assert_eq!(count(&sql, MESSAGES).await, 1);
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_save_without_an_answer_before_its_commit_has_failed() {
    let (settings, sql) = school().await;
    let holder = connect(&settings).await;
    let lock = "BEGIN; SELECT FROM access FOR UPDATE";
    holder.batch_execute(lock).await.unwrap();
    let mut saving = sending(adapter(&settings, "slow-save").await);
    waiting(&sql, "slow-save", &mut saving).await;
    tokio::time::pause();
    let lost = saving.await.unwrap();
    tokio::time::resume();
    assert!(
        matches!(lost, Err(DataError::Store(StoreError::Failed { .. }))),
        "{lost:?}"
    );
    holder.batch_execute("COMMIT").await.unwrap();

    // It is still waiting on the server, but nobody can commit it.
    let store = adapter(&settings, "after").await;
    store.close_gate(&World::Live).await.unwrap();
    assert_eq!(count(&sql, MESSAGES).await, 0);
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_cancelled_save_leaves_nothing_behind() {
    let (settings, sql) = school().await;
    pause_in(&sql, "messages", LOCK, false).await;
    hold(&sql, LOCK).await;
    let store = adapter(&settings, "cancelled").await;
    let mut saving = sending(store.clone());
    waiting(&sql, "cancelled", &mut saving).await;
    saving.abort();
    assert!(saving.await.unwrap_err().is_cancelled());
    locks::release(&sql, LOCK).await;

    // Gets in only when the save's transaction is gone.
    store.close_gate(&World::Live).await.unwrap();
    store.open_gate(&World::Live).await.unwrap();
    assert_eq!(count(&sql, MESSAGES).await, 0);
    let again = sending(store).await.unwrap();
    assert!(matches!(again, Ok(Saved::Now(_))), "{again:?}");
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn opening_the_gate_waits_for_a_switch_that_is_still_being_saved() {
    let (settings, sql) = school().await;
    let (live, store) = (World::Live, adapter(&settings, "switch").await);
    store.close_gate(&live).await.unwrap();
    pause_in(&sql, "release", LOCK, true).await;
    hold(&sql, LOCK).await;
    let mut switching = tokio::spawn(async move {
        let plan = Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: ["pupil-1", "teacher-1"]
                .map(|id| (person(id), wish("new")))
                .to_vec(),
        };
        store.switch(&World::Live, &plan).await
    });
    let (switch, _) = waiting(&sql, "switch", &mut switching).await;
    let other = adapter(&settings, "open").await;
    let mut opening = tokio::spawn(async move { other.open_gate(&World::Live).await });
    let (_, blockers) = waiting(&sql, "open", &mut opening).await;
    assert_eq!(blockers, [switch]);
    locks::release(&sql, LOCK).await;
    switching.await.unwrap().unwrap();
    opening.await.unwrap().unwrap();
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn more_saves_than_connections_all_count() {
    let (settings, sql) = school().await;
    let store = adapter(&settings, "many").await;
    // As many as one sender may send in 24 hours.
    let saves: Vec<_> = (0..50)
        .map(|number| {
            let store = store.clone();
            let form = format!("form {number}");
            tokio::spawn(async move { send(&store, &form, &message("Hello")).await })
        })
        .collect();
    for save in saves {
        assert!(matches!(save.await.unwrap(), Ok(Saved::Now(_))));
    }
    assert_eq!(count(&sql, MESSAGES).await, 50);
    let open = "SELECT count(*) FROM pg_stat_activity WHERE application_name = 'many'";
    assert!(count(&sql, open).await <= 16);
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_character_that_postgres_cannot_store_is_refused() {
    let (settings, sql) = school().await;
    let store = adapter(&settings, "nul").await;
    let refused = Err(DataError::Refused(Refusal::AppRule));
    assert_eq!(send(&store, "a", &message("a\0b")).await, refused);
    let move_to = AccessChange::MoveTo(wish("steps"));
    let (live, ana, now) = (World::Live, person("pupil-1"), school_time());
    store
        .change_access(&live, &ana, &move_to, now)
        .await
        .unwrap();
    let from = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    let from = from.arrive();
    for value in [json!(["\0"]), json!({ "\0": 1 })] {
        let write = put("family-steps", "a", value);
        assert_eq!(store.save(&from, step(1), &write, now).await, refused);
    }
    // Only looks like it. The refused ones left the name of the save free.
    let write = put("family-steps", "a", json!("\\u0000"));
    let saved = store.save(&from, step(1), &write, now).await;
    assert_eq!(saved, Ok(Saved::Now(json!({ "value": "\\u0000" }))));
    let record = store.record(&live, &ana, &extra("family-steps", "a")).await;
    assert_eq!(record, Ok(Some(json!("\\u0000"))));
    assert_eq!(count(&sql, MESSAGES).await, 0);
}

async fn change(store: &Postgres, change: AccessChange) -> PersonAccess {
    let (live, ana) = (World::Live, person("pupil-1"));
    let changed = store.change_access(&live, &ana, &change, school_time());
    changed.await.unwrap()
}

/// Only the first save is stopped, so nothing but our own lock can make the second one wait.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn two_new_records_at_once_are_counted_one_after_the_other() {
    let (settings, sql) = school().await;
    let trigger = format!(
        "INSERT INTO extras SELECT 'family-steps', 'pupil-1', 'key-' || n, '1'
             FROM generate_series(1, 999) n;
         CREATE FUNCTION stop() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock({LOCK}); RETURN NEW; END $$;
         CREATE TRIGGER stop AFTER INSERT ON extras
         FOR EACH ROW WHEN (NEW.key = 'first') EXECUTE FUNCTION stop()"
    );
    sql.batch_execute(&trigger).await.unwrap();
    hold(&sql, LOCK).await;
    change(
        &*adapter(&settings, "move").await,
        AccessChange::MoveTo(wish("steps")),
    )
    .await;
    let saving = |store: Arc<Postgres>, key: &'static str| {
        tokio::spawn(async move {
            let from = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
            let write = put("family-steps", key, json!(1));
            let from = from.sends(key).arrive();
            store.save(&from, step(1), &write, school_time()).await
        })
    };
    let mut first = saving(adapter(&settings, "first").await, "first");
    let (writer, _) = waiting(&sql, "first", &mut first).await;
    let mut second = saving(adapter(&settings, "second").await, "second");
    let (_, blockers) = waiting(&sql, "second", &mut second).await;
    assert_eq!(blockers, [writer]);
    locks::release(&sql, LOCK).await;
    assert!(matches!(first.await.unwrap(), Ok(Saved::Now(_))));
    let refused = Err(DataError::Refused(Refusal::AppRule));
    assert_eq!(second.await.unwrap(), refused);
    assert_eq!(count(&sql, "SELECT count(*) FROM extras").await, 1000);
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn no_deletes_what_the_trial_saved() {
    let (settings, sql) = school().await;
    let store = adapter(&settings, "no").await;
    let start = AccessChange::StartTrial {
        version: version("steps"),
        until: school_time().plus(60),
        copies: None,
    };
    change(&store, start).await;
    let from = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
    let from = from.arrive();
    let write = put("family-steps", "a", json!(1));
    let saved = store.save(&from, step(1), &write, school_time());
    saved.await.unwrap();
    let tried = "SELECT count(*) FROM trial_extras";
    assert_eq!(count(&sql, tried).await, 1);
    change(&store, AccessChange::EndTrial { epoch: epoch(2) }).await;
    assert_eq!(count(&sql, tried).await, 0);
}

/// A trial with 1002 records, because the current version went on saving. A save that writes this
/// key in the trial is stopped just before.
async fn over_the_limit(key: &str) -> (String, Client) {
    let (settings, sql) = school().await;
    let start = AccessChange::StartTrial {
        version: version("steps"),
        until: school_time().plus(60),
        copies: None,
    };
    change(&*adapter(&settings, "start").await, start).await;
    let records = format!(
        "INSERT INTO extras SELECT 'family-steps', 'pupil-1', 'key-' || n, '1'
             FROM generate_series(1, 1000) n;
         INSERT INTO trial_extras SELECT 'family-steps', 'pupil-1', 'tried-' || n, 2, '1'
             FROM generate_series(1, 2) n;
         CREATE FUNCTION stop() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock({LOCK}); RETURN NEW; END $$;
         CREATE TRIGGER stop BEFORE INSERT ON trial_extras
         FOR EACH ROW WHEN (NEW.key = '{key}' AND NEW.value IS NOT NULL) EXECUTE FUNCTION stop()"
    );
    sql.batch_execute(&records).await.unwrap();
    hold(&sql, LOCK).await;
    (settings, sql)
}

/// Saves in the trial, on a connection with this name.
async fn trying(
    settings: &str,
    name: &'static str,
    write: Write,
) -> JoinHandle<Result<Saved, DataError>> {
    let store = adapter(settings, name).await;
    tokio::spawn(async move {
        let from = Visitor::new("pupil-1").on("steps", "family-steps", epoch(2));
        let from = from.sends(name).arrive();
        store.save(&from, step(1), &write, school_time()).await
    })
}

/// Lets a save go on until it waits for a lock or has an answer.
async fn let_run<T>(sql: &Client, name: &str, task: &JoinHandle<T>) {
    let waits = format!(
        "SELECT count(*) FROM pg_stat_activity
         WHERE application_name = '{name}' AND wait_event_type = 'Lock'"
    );
    while !task.is_finished() && count(sql, &waits).await == 0 {}
}

/// If the deletion could land while the new record is counted, there would seem to be no more than
/// before.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_deletion_makes_no_room_for_a_record_that_is_being_added() {
    let (settings, sql) = over_the_limit("new").await;
    let new = put("family-steps", "new", json!(1));
    let adding = trying(&settings, "add", new).await;
    let_run(&sql, "add", &adding).await;
    let delete = Write::DeleteExtra(extra("family-steps", "key-1"));
    let deleting = trying(&settings, "delete", delete).await;
    let_run(&sql, "delete", &deleting).await;
    locks::release(&sql, LOCK).await;
    let refused = Err(DataError::Refused(Refusal::AppRule));
    assert_eq!(adding.await.unwrap(), refused);
    assert_eq!(deleting.await.unwrap(), Ok(Saved::Now(Value::Null)));
}

/// The change found its record and may keep it. If the deletion landed now, the change would add the
/// record again, over the limit.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_record_is_not_deleted_while_it_is_being_changed() {
    let (settings, sql) = over_the_limit("key-1").await;
    let change = put("family-steps", "key-1", json!(2));
    let mut changing = trying(&settings, "change", change).await;
    let (writer, _) = waiting(&sql, "change", &mut changing).await;
    let delete = Write::DeleteExtra(extra("family-steps", "key-1"));
    let mut deleting = trying(&settings, "delete", delete).await;
    let (_, blockers) = waiting(&sql, "delete", &mut deleting).await;
    assert_eq!(blockers, [writer]);
    locks::release(&sql, LOCK).await;
    assert!(matches!(changing.await.unwrap(), Ok(Saved::Now(_))));
    assert_eq!(deleting.await.unwrap(), Ok(Saved::Now(Value::Null)));
    let left = "SELECT count(*) FROM trial_extras WHERE key = 'key-1' AND value IS NOT NULL";
    assert_eq!(count(&sql, left).await, 0);
}

/// With a stopped clock, tokio jumps from one time limit to the next, and its own clock says how
/// long the pause would have waited.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_pause_gives_up_after_five_seconds_in_all() {
    let (settings, sql) = school().await;
    pause_in(&sql, "messages", LOCK, false).await;
    hold(&sql, LOCK).await;
    let mut saving = sending(adapter(&settings, "save").await);
    waiting(&sql, "save", &mut saving).await;
    let store = adapter(&settings, "pause").await;
    let start = tokio::time::Instant::now();
    let mut closing = tokio::spawn(async move { store.close_gate(&World::Live).await });
    waiting(&sql, "pause", &mut closing).await;
    tokio::time::pause();
    let closed = closing.await.unwrap();
    let waited = start.elapsed();
    tokio::time::resume();
    assert!(matches!(closed, Err(StoreError::Failed { .. })));
    assert!(waited.as_secs() <= 5, "{waited:?}");
    locks::release(&sql, LOCK).await;
    let store = adapter(&settings, "after").await;
    assert_eq!(store.gate(&World::Live).await, Ok(Gate::Open));
}

/// The first save goes on running the whole time.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_pause_that_gave_up_keeps_no_save_out() {
    let (settings, sql) = school().await;
    let trigger = format!(
        "CREATE FUNCTION stop() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock({LOCK}); RETURN NEW; END $$;
         CREATE TRIGGER stop BEFORE INSERT ON messages
         FOR EACH ROW WHEN (NEW.text = 'Hello') EXECUTE FUNCTION stop()"
    );
    sql.batch_execute(&trigger).await.unwrap();
    hold(&sql, LOCK).await;
    let mut saving = sending(adapter(&settings, "running").await);
    waiting(&sql, "running", &mut saving).await;

    let limit = Duration::from_millis(100);
    let secret = Secret::new(settings.clone());
    let mut store = Postgres::connect(vec![(World::Live, secret)])
        .await
        .unwrap();
    store.pause_limit = limit;
    let closed = store.close_gate(&World::Live).await;
    assert!(
        matches!(closed, Err(StoreError::Failed { .. })),
        "{closed:?}"
    );
    // Of another person: two saves of one sender wait for each other.
    let from = Visitor::new("teacher-1").sends("other").arrive();
    let write = Write::CreateMessage(NewMessage {
        to: person("pupil-1"),
        about_pupil: person("pupil-1"),
        text: Text::new("Other").unwrap(),
    });
    let other = store.save(&from, step(1), &write, school_time()).await;
    assert!(matches!(other, Ok(Saved::Now(_))), "{other:?}");
    assert_eq!(store.gate(&World::Live).await, Ok(Gate::Open));
    locks::release(&sql, LOCK).await;
    assert!(matches!(saving.await.unwrap(), Ok(Saved::Now(_))));

    // The server has the same limit, or a pause that we gave up would still wait there.
    let limit_of = async |tx: &pool::Tx| -> String {
        let row = tx.row(
            "limit",
            "SELECT current_setting('statement_timeout') AS time",
            &[],
        );
        pool::get(&row.await.unwrap().unwrap(), "time").unwrap()
    };
    store.pause_limit = PAUSE_LIMIT;
    let live = store.pool(&World::Live).unwrap();
    let end = tokio::time::Instant::now() + Duration::from_millis(900);
    let tx = release::begin_until(&live, end).await.unwrap();
    let time = limit_of(&tx).await;
    let time: u32 = time.strip_suffix("ms").unwrap().parse().unwrap();
    assert!(time <= 900, "{time}");
    tx.undo().await;

    // A pause that worked leaves the general limit to the next one on its connection. A rollback
    // would take back even a setting that is meant to stay.
    let gate = store.close_gate(&World::Live).await;
    assert_eq!(gate, Ok(()));
    let next = live.write().await.unwrap();
    assert_eq!(limit_of(&next).await, "10s");
}

/// The gate comes after four of the five seconds, and then the commit hangs.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn the_commit_of_a_pause_gets_only_the_time_that_is_left() {
    let (settings, sql) = school().await;
    pause_in(&sql, "messages", LOCK, false).await;
    let hang = format!(
        "CREATE FUNCTION hang() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock({LOCK} + 1); RETURN NEW; END $$;
         CREATE CONSTRAINT TRIGGER hang AFTER UPDATE ON gate DEFERRABLE INITIALLY DEFERRED
         FOR EACH ROW WHEN (NOT NEW.open) EXECUTE FUNCTION hang()"
    );
    sql.batch_execute(&hang).await.unwrap();
    let holder = hold(&sql, LOCK).await;
    hold(&sql, LOCK + 1).await;
    let mut saving = sending(adapter(&settings, "save").await);
    waiting(&sql, "save", &mut saving).await;
    let store = adapter(&settings, "pause").await;
    let start = tokio::time::Instant::now();
    let mut closing = tokio::spawn(async move { store.close_gate(&World::Live).await });
    waiting(&sql, "pause", &mut closing).await;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(4)).await;
    tokio::time::resume();
    locks::release(&sql, LOCK).await;
    assert!(matches!(saving.await.unwrap(), Ok(Saved::Now(_))));
    while !waiting(&sql, "pause", &mut closing)
        .await
        .1
        .contains(&holder)
    {}

    tokio::time::pause();
    let closed = closing.await.unwrap();
    let waited = start.elapsed();
    tokio::time::resume();
    assert!(
        matches!(closed, Err(StoreError::Unknown { .. })),
        "{closed:?}"
    );
    assert!(waited.as_secs() <= 5, "{waited:?}");

    // Asking waits for that commit, so its answer is final. Then the gate can be opened again.
    let store = adapter(&settings, "ask").await;
    let ask = store.clone();
    let mut asking = tokio::spawn(async move { ask.gate(&World::Live).await });
    waiting(&sql, "ask", &mut asking).await;
    locks::release(&sql, LOCK + 1).await;
    assert_eq!(asking.await.unwrap(), Ok(Gate::Closed));
    store.open_gate(&World::Live).await.unwrap();
    let again = send(&store, "after", &message("Hello")).await;
    assert!(matches!(again, Ok(Saved::Now(_))), "{again:?}");
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_commit_without_time_left_is_not_sent() {
    let (settings, _sql) = school().await;
    let store = adapter(&settings, "late").await;
    let tx = store.pool(&World::Live).unwrap().write().await.unwrap();
    release::set_gate(&tx, Gate::Closed).await.unwrap();
    let committed = tx.commit_until(tokio::time::Instant::now()).await;
    assert!(
        matches!(committed, Err(StoreError::Failed { .. })),
        "{committed:?}"
    );
    assert_eq!(store.gate(&World::Live).await, Ok(Gate::Open));
}

/// Someone's right ends, and then a message is written, all between the two steps of a read.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_read_never_shows_what_came_after_the_right_ended() {
    let (settings, sql) = school().await;
    let holder = connect(&settings).await;
    holder.batch_execute("BEGIN; LOCK messages").await.unwrap();
    let store = adapter(&settings, "reader").await;
    let mut reading = tokio::spawn(async move {
        let from = Visitor::new("pupil-1").arrive();
        let messages = Read::Messages { about_pupil: None };
        store.read(&from, &messages, school_time()).await
    });
    waiting(&sql, "reader", &mut reading).await;
    let later = "UPDATE access SET epoch = 2, last_epoch = 2;
        INSERT INTO messages (\"from\", \"to\", about_pupil, text, sent_at)
            VALUES ('teacher-1', 'pupil-1', 'pupil-1', 'later', '2026-12-23T12:00:00Z');
        COMMIT";
    holder.batch_execute(later).await.unwrap();
    assert_eq!(reading.await.unwrap(), Ok(json!({ "items": [] })));
}

/// Damage is never read as "nothing there", "closed" or "refused".
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_damaged_row_is_an_error_of_its_own() {
    for damage in [
        "UPDATE access SET epoch = 0",
        "UPDATE access SET epoch = 5",
        "UPDATE access SET version = 'NO ID'",
        "UPDATE access SET trial_version = 'steps'",
        "UPDATE people SET role = 'headmaster'",
        "UPDATE release SET release = ''",
        "DELETE FROM release",
        "DELETE FROM gate",
        "INSERT INTO applied_requests (person, action, step, fingerprint)
             SELECT person, action, 1, fingerprint FROM applied_requests WHERE step = 2;
         DELETE FROM applied_requests WHERE step = 2",
    ] {
        let (settings, sql) = school().await;
        let store = adapter(&settings, "damage").await;
        let (from, now) = (Visitor::new("pupil-1").arrive(), school_time());
        store
            .save(&from, step(2), &message("Hello"), now)
            .await
            .unwrap();
        sql.batch_execute(damage).await.unwrap();
        let saved = send(&store, "a form", &message("Hello")).await;
        assert!(
            matches!(saved, Err(DataError::Store(StoreError::Damaged { .. }))),
            "{damage}: {saved:?}"
        );
        assert_eq!(count(&sql, MESSAGES).await, 1, "{damage}");
    }
}

/// Nobody becomes a pupil, or a stranger, because we can't read what they are.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn an_unknown_role_is_damage() {
    let (settings, sql) = school().await;
    let store = adapter(&settings, "role").await;
    let damage = "UPDATE people SET role = 'headmaster' WHERE id = 'pupil-1'";
    sql.batch_execute(damage).await.unwrap();
    let role = store.role(&World::Live, &person("pupil-1")).await;
    let why = "a stored row cannot be read: a person has an unknown role";
    assert_eq!(role.unwrap_err().to_string(), why);
    let role = store.role(&World::Live, &person("teacher-1")).await;
    assert_eq!(role, Ok(Some(Role::Teacher)));
}

/// Machines on the one server of the test, or none at all.
struct Machines {
    port: Option<u16>,
    user: &'static str,
    database: String,
}

impl Machines {
    /// The database of this connection string is in every machine.
    fn with(settings: &str, user: &'static str) -> Arc<Self> {
        let of = |name: &str| {
            let mut parts = settings.split(' ');
            parts.find_map(|part| Some(part.strip_prefix(name)?.to_owned()))
        };
        Arc::new(Self {
            port: Some(of("port=").unwrap().parse().unwrap()),
            user,
            database: of("dbname=").unwrap(),
        })
    }
}

impl Tunnels for Machines {
    /// Without a port, the machine never answers.
    fn open<'a>(&'a self, _: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            let Some(port) = self.port else {
                return std::future::pending().await;
            };
            let stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await;
            Ok(Box::new(stream.unwrap()) as Box<dyn Tunnel>)
        })
    }

    fn login(&self, _: &MachineId) -> Result<Login, StoreError> {
        Ok(Login {
            user: self.user.to_owned(),
            password: Secret::new("hunter2".to_owned()),
            database: self.database.clone(),
        })
    }
}

fn silent() -> Arc<Machines> {
    Arc::new(Machines {
        port: None,
        user: "app",
        database: "app".to_owned(),
    })
}

pub fn machine(id: &str) -> MachineId {
    MachineId::new(id).unwrap()
}

fn is_pending<T>(call: std::pin::Pin<&mut (impl Future<Output = T> + ?Sized)>) -> bool {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    call.poll(&mut context).is_pending()
}

/// The new machine doesn't answer. Until it does, the world has no database, its machine is taken,
/// and a second call ends the first one at once.
#[tokio::test(start_paused = true)]
async fn a_world_that_is_being_connected_has_no_database_and_can_be_moved_again() {
    let store = Postgres::on_machines(silent());
    let (live, test) = (
        World::Live,
        World::Test(TestWorldId::new("test-1").unwrap()),
    );
    let (first, second) = (machine("machine-1"), machine("machine-2"));
    let why = |answer: Result<(), StoreError>| match answer {
        Err(StoreError::Failed { why }) => why,
        other => panic!("{other:?}"),
    };
    let start = tokio::time::Instant::now();
    let mut connecting = Connections::connect(&store, &live, &first);
    assert!(is_pending(connecting.as_mut()));
    assert!(store.pool(&live).is_err());
    let refused = why(Connections::connect(&store, &test, &first).await);
    assert!(refused.contains("another world"), "{refused}");

    let mut again = Connections::connect(&store, &live, &second);
    // It ends the first one, and that needs the other tasks once.
    assert!(is_pending(again.as_mut()));
    tokio::task::yield_now().await;
    assert!(is_pending(again.as_mut()));
    let moved = why(connecting.await);
    assert!(moved.contains("moved"), "{moved}");
    // The first one took nothing away from the second one.
    let refused = why(Connections::connect(&store, &test, &second).await);
    assert!(refused.contains("another world"), "{refused}");

    store.disconnect(&live).await.unwrap();
    let moved = why(again.await);
    assert!(moved.contains("moved"), "{moved}");
    assert!(store.pool(&live).is_err());
    assert!(start.elapsed().is_zero(), "it waited for the machine");
}

/// The second call is still ending the first one when the third comes and gets ahead of it.
#[tokio::test(start_paused = true)]
async fn of_three_moves_at_once_the_last_one_counts_and_the_others_end_at_once() {
    let (store, live) = (Postgres::on_machines(silent()), World::Live);
    let machines = ["machine-1", "machine-2", "machine-3"].map(machine);
    let start = tokio::time::Instant::now();
    let calls = machines
        .iter()
        .map(|its| Connections::connect(&store, &live, its));
    let mut calls: Vec<_> = calls.collect();
    for call in &mut calls {
        assert!(is_pending(call.as_mut()));
    }
    tokio::task::yield_now().await;
    assert!(is_pending(calls[1].as_mut()));
    for number in [2, 0] {
        let ended = calls.remove(number).await;
        assert!(
            matches!(&ended, Err(StoreError::Failed { why }) if why.contains("moved")),
            "{ended:?}"
        );
    }
    assert!(start.elapsed().is_zero(), "it waited for the machine");
    assert!(is_pending(calls[0].as_mut()));
}

#[tokio::test(start_paused = true)]
async fn a_machine_that_never_answers_is_given_up_and_is_free_again() {
    let store = Postgres::on_machines(silent());
    let (live, test) = (
        World::Live,
        World::Test(TestWorldId::new("test-1").unwrap()),
    );
    for world in [&live, &test] {
        let connected = Connections::connect(&store, world, &machine("machine-1")).await;
        let Err(StoreError::Failed { why }) = connected else {
            panic!("{connected:?}")
        };
        assert!(why.contains("in time"), "{why}");
    }
}

/// Its locks would stay, so the world would hang at its first save.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn an_old_connection_that_we_may_not_end_is_an_error() {
    let (settings, sql) = school().await;
    let owner = "GRANT USAGE ON SCHEMA public TO vx_live;
        GRANT ALL ON ALL TABLES IN SCHEMA public TO vx_live";
    sql.batch_execute(owner).await.unwrap();
    // `sql` is the connection of the superuser.
    let store = Postgres::on_machines(Machines::with(&settings, "vx_live"));
    let connected = Connections::connect(&store, &World::Live, &machine("machine-1")).await;
    assert!(
        matches!(connected, Err(StoreError::Failed { .. })),
        "{connected:?}"
    );
    assert!(store.pool(&World::Live).is_err());
    assert_eq!(count(&sql, MESSAGES).await, 0, "it was not ended");

    // Without it, the same store works.
    let name = settings.rsplit('=').next().unwrap();
    let admin = connect(&settings.replace(name, "postgres")).await;
    drop(sql);
    let there = format!("SELECT count(*) FROM pg_stat_activity WHERE datname = '{name}'");
    while count(&admin, &there).await > 0 {}
    let connected = Connections::connect(&store, &World::Live, &machine("machine-1")).await;
    assert_eq!(connected, Ok(()));
    assert_eq!(store.gate(&World::Live).await, Ok(Gate::Open));
}

/// Between its last statement and its commit, the world is moved. "Unknown" would leave the caller
/// in doubt about something that can't have happened.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_commit_that_was_never_sent_has_failed() {
    let (settings, _sql) = school().await;
    let store = Postgres::on_machines(Machines::with(&settings, "postgres"));
    let (live, first) = (World::Live, machine("machine-1"));
    Connections::connect(&store, &live, &first).await.unwrap();
    let tx = store.pool(&live).unwrap().write().await.unwrap();
    release::set_gate(&tx, Gate::Closed).await.unwrap();
    store.disconnect(&live).await.unwrap();
    let committed = tx.finish(Ok::<_, StoreError>(())).await;
    assert!(
        matches!(committed, Err(StoreError::Failed { .. })),
        "{committed:?}"
    );
    Connections::connect(&store, &live, &first).await.unwrap();
    assert_eq!(store.gate(&live).await, Ok(Gate::Open));
}

/// The server was told to end it, and it is still there with its locks.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn an_old_connection_that_does_not_end_is_an_error_until_it_does() {
    let (settings, sql) = school().await;
    let old: i32 = sql
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let signal = |name: &str| {
        let container = std::env::var("VX_PG_CONTAINER").unwrap();
        let sent = std::process::Command::new("docker")
            .args(["exec", &container, "kill", name, &old.to_string()])
            .status();
        assert!(sent.unwrap().success());
    };
    let store = Postgres::on_machines(Machines::with(&settings, "postgres"));
    let (live, first) = (World::Live, machine("machine-1"));
    signal("-STOP");
    let connected = Connections::connect(&store, &live, &first).await;
    let is_open = store.pool(&live).is_ok();
    signal("-CONT");
    assert!(
        matches!(&connected, Err(StoreError::Failed { why }) if why.contains("1 are left")),
        "{connected:?}"
    );
    assert!(!is_open);
    let connected = Connections::connect(&store, &live, &first).await;
    assert_eq!(connected, Ok(()));
    assert!(sql.batch_execute("SELECT 1").await.is_err());
}
