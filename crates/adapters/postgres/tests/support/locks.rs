use std::fmt::Debug;
use tokio::task::JoinHandle;
use tokio_postgres::Client;

/// PostgreSQL's complete advisory-lock identity, independent of the adapter's chosen key.
pub async fn advisory(
    client: &Client,
    pid: i32,
    mode: &str,
    granted: bool,
) -> (i64, i64, i64, i32) {
    let rows = client
        .query(
            "SELECT database::bigint, classid::bigint, objid::bigint, objsubid::int FROM pg_locks
         WHERE locktype='advisory' AND pid=$1 AND mode=$2 AND granted=$3",
            &[&pid, &mode, &granted],
        )
        .await
        .unwrap();
    assert_eq!(
        rows.len(),
        1,
        "expected one {mode} advisory lock for backend {pid}"
    );
    let row = &rows[0];
    (row.get(0), row.get(1), row.get(2), row.get(3))
}

pub async fn hold(client: &Client, key: i64) -> i32 {
    client
        .query_one("SELECT pg_advisory_lock($1)", &[&key])
        .await
        .unwrap();
    client
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0)
}

pub async fn release(client: &Client, key: i64) {
    let unlocked: bool = client
        .query_one("SELECT pg_advisory_unlock($1)", &[&key])
        .await
        .unwrap()
        .get(0);
    assert!(unlocked, "the fixture must own the lock it releases");
}

/// Stop inside the real SQL operation. A deferred trigger runs inside COMMIT, after the
/// switch already owns the release row. These hooks never decide adapter behavior.
pub async fn pause_in(client: &Client, table: &str, key: i64, deferred: bool) {
    assert!(
        [
            "release",
            "assignments",
            "messages",
            "submissions",
            "extras"
        ]
        .contains(&table)
    );
    client
        .batch_execute(&format!(
            "CREATE FUNCTION vx_pause() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock({key}); RETURN NEW; END $$;"
        ))
        .await
        .unwrap();
    let trigger = if deferred {
        format!(
            "CREATE CONSTRAINT TRIGGER vx_pause AFTER UPDATE ON {table} DEFERRABLE INITIALLY DEFERRED"
        )
    } else {
        format!("CREATE TRIGGER vx_pause BEFORE INSERT ON {table}")
    };
    client
        .batch_execute(&format!(
            "{trigger} FOR EACH ROW EXECUTE FUNCTION vx_pause()"
        ))
        .await
        .unwrap();
}

/// Observe a backend's *actual* lock wait, racing early task completion. No sleeps, elapsed
/// time, optimistic yield counts, or assertion that an unpolled future is blocked.
pub async fn waiting<T: Debug>(
    observer: &Client,
    name: &str,
    task: &mut JoinHandle<T>,
) -> (i32, Vec<i32>) {
    loop {
        let parameters: &[&(dyn tokio_postgres::types::ToSql + Sync)] = &[&name];
        let query = observer.query(
            "SELECT pid, pg_blocking_pids(pid) FROM pg_stat_activity
             WHERE datname=current_database() AND application_name=$1 AND wait_event_type='Lock'",
            parameters,
        );
        tokio::select! {
            result = &mut *task => panic!("{name} finished before its required database lock wait: {result:?}"),
            rows = query => {
                if let Some(row) = rows.unwrap().first() {
                    return (row.get(0), row.get(1));
                }
            }
        }
    }
}
