//! Infrastructure check, not an adapter test: exercise the SQL and fault apparatus first.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "mod.rs"]
#[allow(dead_code)]
mod support;
use support::db::connect;
use support::*;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let case = Case::new().await;
    let client = case.raw("preflight").await;
    let counts = client
        .query_one(
            "SELECT (SELECT count(*) FROM submissions), (SELECT count(*) FROM messages)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!((counts.get::<_, i64>(0), counts.get::<_, i64>(1)), (13, 6));
    prove_row_lock(&case).await;
    prove_deferred_commit_and_socket_cut(&case).await;
    prove_roles(&case).await;
    client
        .batch_execute("UPDATE gate SET open=false")
        .await
        .unwrap();
    drop(client);
    crash_postgres();
    let restarted = case.raw("after-crash").await;
    assert!(
        !restarted
            .query_one("SELECT open FROM gate", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    assert_eq!(
        restarted
            .query_one("SELECT release FROM release", &[])
            .await
            .unwrap()
            .get::<_, String>(0),
        "preflight-new"
    );
    eprintln!(
        "fixture preflight OK: seeded real Postgres, observed locks, socket lost during COMMIT, late commit, role denial, durable crash recovery"
    );
}

async fn prove_row_lock(case: &Case) {
    let holder = case.raw("row-holder").await;
    holder
        .batch_execute("BEGIN; SELECT person FROM access WHERE person='pupil-1' FOR UPDATE")
        .await
        .unwrap();
    let pid: i32 = holder
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let waiter = case.raw("row-waiter").await;
    let mut task = tokio::spawn(async move {
        waiter
            .batch_execute(
                "BEGIN; SELECT person FROM access WHERE person='pupil-1' FOR SHARE; COMMIT",
            )
            .await
    });
    let observer = case.raw("row-observer").await;
    assert!(
        waiting(&observer, "row-waiter", &mut task)
            .await
            .1
            .contains(&pid)
    );
    holder.batch_execute("COMMIT").await.unwrap();
    task.await.unwrap().unwrap();
}

async fn prove_deferred_commit_and_socket_cut(case: &Case) {
    let holder = case.raw("commit-holder").await;
    pause_in(&holder, "release", 91999, true).await;
    let pid = hold(&holder, 91999).await;
    let proxy = CutConnection::new(case.port).await;
    let writer = connect(&case.config(&case.live_db, "vx_live", "commit-writer", proxy.port)).await;
    writer
        .batch_execute("BEGIN; UPDATE release SET release='preflight-new'")
        .await
        .unwrap();
    let mut committing = tokio::spawn(async move { writer.batch_execute("COMMIT").await });
    let (backend, blockers) = waiting(&holder, "commit-writer", &mut committing).await;
    assert!(blockers.contains(&pid));
    assert_eq!(
        advisory(&holder, pid, "ExclusiveLock", true).await,
        advisory(&holder, backend, "ExclusiveLock", false).await
    );
    let other = connect(&case.config(&case.live_db, "vx_live", "pool-other", proxy.port)).await;
    let held = proxy.cut(backend).await;
    assert_eq!(
        other
            .query_one("SELECT 1::int", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        1
    );
    assert!(
        committing.await.unwrap().is_err(),
        "adapter-facing socket must really be broken"
    );
    assert_eq!(
        holder
            .query_one("SELECT release FROM release", &[])
            .await
            .unwrap()
            .get::<_, String>(0),
        "release-1"
    );
    let reader = case.raw("commit-reader").await;
    let mut read = tokio::spawn(async move {
        reader
            .query_one("SELECT release FROM release FOR UPDATE", &[])
            .await
    });
    assert!(
        waiting(&holder, "commit-reader", &mut read)
            .await
            .1
            .contains(&backend)
    );
    release(&holder, 91999).await;
    assert_eq!(
        read.await.unwrap().unwrap().get::<_, String>(0),
        "preflight-new"
    );
    held.finish().await;
}

async fn prove_roles(case: &Case) {
    let denied = tokio_postgres::connect(
        &case.config(&case.live_db, "vx_test", "forbidden", case.port),
        tokio_postgres::NoTls,
    )
    .await;
    assert_eq!(
        denied.err().unwrap().code(),
        Some(&tokio_postgres::error::SqlState::INSUFFICIENT_PRIVILEGE)
    );
    let allowed = connect(&case.config(&case.test_db, "vx_test", "allowed", case.port)).await;
    assert_eq!(
        allowed
            .query_one("SELECT count(*) FROM people", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        10
    );
}
