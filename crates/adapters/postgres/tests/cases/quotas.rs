use crate::support::*;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::task::JoinHandle;
use tokio_postgres::Client;
use yours_adapter_postgres::v1::Postgres;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{NewAssignment, NewMessage, Write};
use yours_core::ids::ClassId;
use yours_core::ports::live::{
    AccessChange, ChangeError, CopyRecords, DataError, LiveStore, Saved,
};
use yours_core::serves::World;
use yours_core::text::Text;
use yours_core::time::TextTime;
use yours_testkit::build::{
    Visitor, epoch, extra, family, person, put, school_time, step, version, wish,
};

const STOP: i64 = 91_004;

async fn setup(
    records: i32,
    trial_family: &str,
) -> (Case, Arc<Postgres>, Client, Visitor, Visitor) {
    let case = Case::new().await;
    let store = case.adapter("quota-setup").await;
    let sql = case.raw("quota-observer").await;
    store
        .change_access(
            &World::Live,
            &person("pupil-3"),
            &AccessChange::MoveTo(wish("steps")),
            school_time(),
        )
        .await
        .unwrap();
    sql.execute(
        "INSERT INTO extras SELECT 'family-steps', 'pupil-3', 'seed-' || n, '1'::jsonb
        FROM generate_series(1, $1::integer) n",
        &[&records],
    )
    .await
    .unwrap();
    let copies = CopyRecords {
        from: family("family-steps"),
        to: family(trial_family),
    };
    let copies = (copies.from != copies.to).then_some(copies);
    store
        .change_access(
            &World::Live,
            &person("pupil-3"),
            &AccessChange::StartTrial {
                version: version("rebuilt"),
                until: school_time().plus(3600),
                copies,
            },
            school_time(),
        )
        .await
        .unwrap();
    let current = Visitor::new("pupil-3")
        .on("steps", "family-steps", epoch(2))
        .sends("current");
    let trial = Visitor::new("pupil-3")
        .on("rebuilt", trial_family, epoch(3))
        .sends("trial");
    (case, store, sql, current, trial)
}

fn accept() -> AccessChange {
    AccessChange::Accept { epoch: epoch(3) }
}

async fn save(
    store: &Postgres,
    who: &Visitor,
    number: u16,
    write: Write,
) -> Result<Saved, DataError> {
    store
        .save(&who.arrive(), step(number), &write, who.now)
        .await
}

/// Compare actual persisted rows, including tombstones, epochs and repeat answers.
async fn snapshot(sql: &Client) -> Value {
    sql.query_one("SELECT jsonb_build_object(
        'access', (SELECT jsonb_agg(to_jsonb(a) ORDER BY person) FROM access a),
        'extras', (SELECT jsonb_agg(to_jsonb(e) ORDER BY family, person, key) FROM extras e),
        'trial', (SELECT jsonb_agg(to_jsonb(t) ORDER BY family, person, key) FROM trial_extras t),
        'repeats', (SELECT jsonb_agg(to_jsonb(r) ORDER BY person, action, step) FROM applied_requests r))",
        &[]).await.unwrap().get(0)
}

async fn count(sql: &Client, family: &str) -> i64 {
    sql.query_one(
        "SELECT count(*) FROM extras WHERE person='pupil-3' AND family=$1",
        &[&family],
    )
    .await
    .unwrap()
    .get(0)
}

async fn value(sql: &Client, family: &str, key: &str) -> Option<Value> {
    sql.query_opt(
        "SELECT value FROM extras WHERE person='pupil-3' AND family=$1 AND key=$2",
        &[&family, &key],
    )
    .await
    .unwrap()
    .map(|row| row.get(0))
}

#[tokio::test]
async fn refused_yes_rolls_back_deletions_overwrites_and_inserts() {
    let (_, store, sql, current, trial) = setup(998, "family-steps").await;
    save(&store, &trial, 1, put("family-steps", "seed-1", json!(2)))
        .await
        .unwrap();
    save(
        &store,
        &trial,
        2,
        Write::DeleteExtra(extra("family-steps", "seed-2")),
    )
    .await
    .unwrap();
    for (number, key) in [(3, "trial-a"), (4, "trial-b"), (5, "trial-c")] {
        save(&store, &trial, number, put("family-steps", key, json!(3)))
            .await
            .unwrap();
    }
    save(
        &store,
        &current,
        1,
        put("family-steps", "current-new", json!(4)),
    )
    .await
    .unwrap();
    let before = snapshot(&sql).await;
    assert_eq!(
        store
            .change_access(&World::Live, &trial.person, &accept(), trial.now)
            .await,
        Err(ChangeError::TooManyRecords)
    );
    assert_eq!(
        snapshot(&sql).await,
        before,
        "a refused yes must roll back every physical row"
    );
    // The overlay now contains 1,001 records: edits and deletions still work, additions do not.
    save(&store, &trial, 6, put("family-steps", "trial-a", json!(5)))
        .await
        .unwrap();
    let edited = snapshot(&sql).await;
    assert_eq!(
        save(
            &store,
            &trial,
            7,
            put("family-steps", "one-too-many", json!(6))
        )
        .await,
        Err(DataError::Refused(Refusal::AppRule))
    );
    assert_eq!(
        snapshot(&sql).await,
        edited,
        "a refused addition must not consume its repeat key"
    );
    save(
        &store,
        &trial,
        7,
        Write::DeleteExtra(extra("family-steps", "trial-b")),
    )
    .await
    .unwrap();
    store
        .change_access(&World::Live, &trial.person, &accept(), trial.now)
        .await
        .unwrap();
    assert_eq!(count(&sql, "family-steps").await, 1000);
    assert_eq!(value(&sql, "family-steps", "seed-1").await, Some(json!(2)));
    assert_eq!(value(&sql, "family-steps", "seed-2").await, None);
    assert_eq!(value(&sql, "family-steps", "trial-a").await, Some(json!(5)));
    assert_eq!(value(&sql, "family-steps", "trial-b").await, None);
    assert_eq!(snapshot(&sql).await["trial"], Value::Null);
}

#[tokio::test]
async fn refused_join_rolls_back_copies_and_trial_rows() {
    let (_, store, sql, _, trial) = setup(1000, "family-shared").await;
    sql.batch_execute("INSERT INTO extras VALUES ('family-shared','pupil-3','seed-1','9')")
        .await
        .unwrap();
    save(
        &store,
        &trial,
        1,
        Write::DeleteExtra(extra("family-shared", "seed-2")),
    )
    .await
    .unwrap();
    save(
        &store,
        &trial,
        2,
        put("family-shared", "trial-new", json!(2)),
    )
    .await
    .unwrap();
    // Accepted after the trial's last save, so only the yes finds one record too many.
    sql.batch_execute(
        "INSERT INTO extras VALUES ('family-shared','pupil-3','destination-only','8')",
    )
    .await
    .unwrap();
    let yes = accept();
    let before = snapshot(&sql).await;
    assert_eq!(
        store
            .change_access(&World::Live, &trial.person, &yes, trial.now)
            .await,
        Err(ChangeError::TooManyRecords)
    );
    assert_eq!(
        snapshot(&sql).await,
        before,
        "copy, overwrite and trial deletion must all roll back"
    );
    save(
        &store,
        &trial,
        3,
        Write::DeleteExtra(extra("family-shared", "destination-only")),
    )
    .await
    .unwrap();
    store
        .change_access(&World::Live, &trial.person, &yes, trial.now)
        .await
        .unwrap();
    // The overlapping seed-1 counts once, and the trial tombstones apply after the copy.
    assert_eq!(count(&sql, "family-shared").await, 1000);
    assert_eq!(count(&sql, "family-steps").await, 1000);
    assert_eq!(value(&sql, "family-shared", "seed-1").await, Some(json!(1)));
    assert_eq!(value(&sql, "family-shared", "seed-2").await, None);
    assert_eq!(value(&sql, "family-steps", "seed-2").await, Some(json!(1)));
    assert_eq!(value(&sql, "family-shared", "destination-only").await, None);
    assert_eq!(
        value(&sql, "family-shared", "trial-new").await,
        Some(json!(2))
    );
    assert_eq!(snapshot(&sql).await["trial"], Value::Null);
}

async fn pause_key(sql: &Client, key: &str) -> i32 {
    pause_in(sql, "extras", STOP, false).await;
    sql.batch_execute(&format!(
        "DROP TRIGGER vx_pause ON extras;
        CREATE TRIGGER vx_pause BEFORE INSERT ON extras
        FOR EACH ROW WHEN (NEW.key = '{key}') EXECUTE FUNCTION vx_pause()"
    ))
    .await
    .unwrap();
    hold(sql, STOP).await
}

fn saving(store: Arc<Postgres>, who: Visitor) -> JoinHandle<Result<Saved, DataError>> {
    tokio::spawn(async move {
        save(
            &store,
            &who,
            1,
            put("family-steps", "current-new", json!(4)),
        )
        .await
    })
}

#[tokio::test]
async fn current_save_before_yes_rechecks_the_quota_and_preserves_the_trial() {
    let (case, store, sql, current, trial) = setup(999, "family-steps").await;
    save(
        &store,
        &trial,
        1,
        put("family-steps", "trial-new", json!(2)),
    )
    .await
    .unwrap();
    let before = snapshot(&sql).await;
    let holder = pause_key(&sql, "current-new").await;
    let mut saving = saving(case.adapter("save-first").await, current);
    let (writer, blockers) = waiting(&sql, "save-first", &mut saving).await;
    assert!(blockers.contains(&holder));
    let yes_store = case.adapter("yes-second").await;
    let mut yes = tokio::spawn(async move {
        yes_store
            .change_access(&World::Live, &trial.person, &accept(), trial.now)
            .await
    });
    assert!(
        waiting(&sql, "yes-second", &mut yes)
            .await
            .1
            .contains(&writer)
    );
    release(&sql, STOP).await;
    assert!(matches!(saving.await.unwrap(), Ok(Saved::Now(_))));
    assert_eq!(yes.await.unwrap(), Err(ChangeError::TooManyRecords));
    let after = snapshot(&sql).await;
    assert_eq!(after["access"], before["access"]);
    assert_eq!(after["trial"], before["trial"]);
    assert_eq!(count(&sql, "family-steps").await, 1000);
    assert_eq!(
        value(&sql, "family-steps", "current-new").await,
        Some(json!(4))
    );
    assert_eq!(value(&sql, "family-steps", "trial-new").await, None);
    assert_eq!(after["repeats"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn yes_before_current_save_fences_the_old_epoch_at_the_quota() {
    let (case, store, sql, current, trial) = setup(999, "family-steps").await;
    save(
        &store,
        &trial,
        1,
        put("family-steps", "trial-new", json!(2)),
    )
    .await
    .unwrap();
    let holder = pause_key(&sql, "trial-new").await;
    let yes_store = case.adapter("yes-first").await;
    let mut yes = tokio::spawn(async move {
        yes_store
            .change_access(&World::Live, &trial.person, &accept(), trial.now)
            .await
    });
    let (accepting, blockers) = waiting(&sql, "yes-first", &mut yes).await;
    assert!(blockers.contains(&holder));
    let mut saving = saving(case.adapter("save-second").await, current);
    assert!(
        waiting(&sql, "save-second", &mut saving)
            .await
            .1
            .contains(&accepting)
    );
    release(&sql, STOP).await;
    let accepted = yes.await.unwrap().unwrap();
    assert_eq!(accepted.version(), &wish("rebuilt"));
    assert_eq!(accepted.epoch(), epoch(4));
    assert_eq!(
        saving.await.unwrap(),
        Err(DataError::Refused(Refusal::NotCurrent))
    );
    assert_eq!(count(&sql, "family-steps").await, 1000);
    assert_eq!(
        value(&sql, "family-steps", "trial-new").await,
        Some(json!(2))
    );
    assert_eq!(value(&sql, "family-steps", "current-new").await, None);
    let after = snapshot(&sql).await;
    assert_eq!(after["trial"], Value::Null);
    assert_eq!(after["repeats"].as_array().unwrap().len(), 1);
}

fn hello() -> Write {
    Write::CreateMessage(NewMessage {
        to: person("pupil-5"),
        about_pupil: person("pupil-5"),
        text: Text::new("Hello").unwrap(),
    })
}

fn task() -> Write {
    Write::CreateAssignment(NewAssignment {
        class: ClassId::new("class-7b").unwrap(),
        title: Text::new("A task").unwrap(),
        instructions: Text::new("Write.").unwrap(),
        deadline: TextTime(school_time().plus(60)),
    })
}

/// `filled` brings teacher-1 to just below one of the limits. Then two saves come at the same moment, and
/// only one of them fits.
async fn one_of_two(table: &str, author: &str, filled: &str, write: fn() -> Write) {
    let case = Case::new().await;
    let sql = case.raw("observer").await;
    sql.batch_execute(filled).await.unwrap();
    let count = async || -> i64 {
        let rows = format!("SELECT count(*) FROM {table}");
        sql.query_one(&rows, &[]).await.unwrap().get(0)
    };
    let before = count().await;
    pause_in(&sql, table, STOP, false).await;
    sql.batch_execute(&format!(
        "DROP TRIGGER vx_pause ON {table};
        CREATE TRIGGER vx_pause BEFORE INSERT ON {table}
        FOR EACH ROW WHEN (NEW.{author} = 'teacher-1') EXECUTE FUNCTION vx_pause()"
    ))
    .await
    .unwrap();
    let holder = hold(&sql, STOP).await;
    let start = async |name: &'static str| {
        let (store, who) = (case.adapter(name).await, Visitor::new("teacher-1"));
        tokio::spawn(async move { save(&store, &who.sends(name), 1, write()).await })
    };
    let mut first = start("first").await;
    let (writer, blockers) = waiting(&sql, "first", &mut first).await;
    assert!(blockers.contains(&holder));
    let mut second = start("second").await;
    let (_, blockers) = waiting(&sql, "second", &mut second).await;
    assert!(
        blockers.contains(&writer),
        "the second save must wait for the first one of the same sender"
    );
    // Another sender does not wait for them.
    let other = Visitor::new("teacher-2");
    let saved = save(&*case.adapter("other").await, &other, 1, write()).await;
    assert!(matches!(saved, Ok(Saved::Now(_))), "{saved:?}");

    release(&sql, STOP).await;
    assert!(matches!(first.await.unwrap(), Ok(Saved::Now(_))));
    assert_eq!(
        second.await.unwrap(),
        Err(DataError::Refused(Refusal::AppRule))
    );
    assert_eq!(count().await, before + 2);
}

fn messages(count: u32, characters: u32) -> String {
    format!(
        "INSERT INTO messages (\"from\",\"to\",about_pupil,text,sent_at)
         SELECT 'teacher-1','pupil-5','pupil-5',repeat('a',{characters}),'2026-12-23T11:00:00Z'
         FROM generate_series(1,{count})"
    )
}

#[tokio::test]
async fn two_messages_at_once_cannot_both_be_number_50() {
    one_of_two("messages", "\"from\"", &messages(49, 1), hello).await;
}

/// 72 KiB less the five bytes of one more.
#[tokio::test]
async fn two_messages_at_once_cannot_both_be_the_last_of_72_kib() {
    let filled = messages(8, 8192) + ";" + &messages(1, 8187);
    one_of_two("messages", "\"from\"", &filled, hello).await;
}

#[tokio::test]
async fn two_assignments_at_once_cannot_both_be_number_50() {
    let filled = "INSERT INTO assignments (class,title,instructions,deadline,created_by,created_at)
         SELECT 'class-7b','Task','Work','2026-12-24T12:00:00Z','teacher-1','2026-12-23T11:00:00Z'
         FROM generate_series(1,49)";
    one_of_two("assignments", "created_by", filled, task).await;
}
