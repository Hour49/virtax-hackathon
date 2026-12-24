use crate::support::*;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::task::JoinHandle;
use tokio_postgres::Client;
use yours_adapter_postgres::v1::Postgres;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::Write;
use yours_core::ports::live::{
    AccessChange, ChangeError, CopyRecords, DataError, LiveStore, Saved,
};
use yours_core::serves::World;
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
    store
        .change_access(
            &World::Live,
            &person("pupil-3"),
            &AccessChange::StartTrial {
                version: version("rebuilt"),
                until: school_time().plus(3600),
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

fn accept(copy_records: Option<CopyRecords>) -> AccessChange {
    AccessChange::Accept {
        epoch: epoch(3),
        copy_records,
    }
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
            .change_access(&World::Live, &trial.person, &accept(None), trial.now)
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
        .change_access(&World::Live, &trial.person, &accept(None), trial.now)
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
    sql.batch_execute("INSERT INTO extras VALUES
        ('family-shared','pupil-3','seed-1','9'), ('family-shared','pupil-3','destination-only','8')")
        .await.unwrap();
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
    let yes = accept(Some(CopyRecords {
        from: family("family-steps"),
        to: family("family-shared"),
    }));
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
            .change_access(&World::Live, &trial.person, &accept(None), trial.now)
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
            .change_access(&World::Live, &trial.person, &accept(None), trial.now)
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
