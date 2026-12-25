use crate::support::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Barrier;
use tokio::task::JoinHandle;
use yours_adapter_postgres::v1::Postgres;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::ports::live::{
    AccessChange, DataError, Gate, LiveStore, ReleaseState, Saved, Session, StoreError, SwitchError,
};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::text::Text;
use yours_testkit::build::{
    Visitor, epoch, person, release as release_id, school_time, step, wish,
};

const SAVE_LOCK: i64 = 91001;
const COMMIT_LOCK: i64 = 91002;

fn message() -> Write {
    Write::CreateMessage(NewMessage {
        to: person("teacher-1"),
        about_pupil: person("pupil-1"),
        text: Text::new("A real save").unwrap(),
    })
}

fn save(adapter: Arc<Postgres>, visitor: Visitor) -> JoinHandle<Result<Saved, DataError>> {
    tokio::spawn(async move {
        adapter
            .save(&visitor.arrive(), step(1), &message(), visitor.now)
            .await
    })
}

async fn paused_save(
    case: &Case,
) -> (
    tokio_postgres::Client,
    i32,
    JoinHandle<Result<Saved, DataError>>,
) {
    let blocker = case.raw("holder").await;
    pause_in(&blocker, "messages", SAVE_LOCK, false).await;
    let holder = hold(&blocker, SAVE_LOCK).await;
    let mut saving = save(case.adapter("incumbent").await, Visitor::new("pupil-1"));
    let (writer, blockers) = waiting(&blocker, "incumbent", &mut saving).await;
    assert!(
        blockers.contains(&holder),
        "save must reach the SQL mutation"
    );
    (blocker, writer, saving)
}

#[tokio::test]
async fn concurrent_equal_saves_apply_once_and_return_the_original_answer() {
    let case = Case::new().await;
    let (blocker, writer, first) = paused_save(&case).await;
    let mut second = save(case.adapter("duplicate").await, Visitor::new("pupil-1"));
    let (_, blockers) = waiting(&blocker, "duplicate", &mut second).await;
    assert!(
        blockers.contains(&writer),
        "a duplicate must wait for the first transaction's repeat key"
    );
    release(&blocker, SAVE_LOCK).await;
    let Saved::Now(answer) = first.await.unwrap().unwrap() else {
        panic!("first save was not applied")
    };
    assert_eq!(second.await.unwrap(), Ok(Saved::Before(answer)));
    let row = blocker
        .query_one(
            "SELECT count(*) FROM messages WHERE text='A real save'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(
        blocker
            .query_one("SELECT count(*) FROM applied_requests", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}

#[tokio::test]
async fn a_save_waiting_for_the_access_row_refuses_the_newly_stale_epoch() {
    let case = Case::new().await;
    let blocker = case.raw("epoch-holder").await;
    blocker
        .batch_execute("BEGIN; SELECT person FROM access WHERE person='pupil-1' FOR UPDATE")
        .await
        .unwrap();
    let holder: i32 = blocker
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let mut saving = save(case.adapter("stale").await, Visitor::new("pupil-1"));
    let observer = case.raw("observer").await;
    assert!(
        waiting(&observer, "stale", &mut saving)
            .await
            .1
            .contains(&holder)
    );
    blocker
        .batch_execute("UPDATE access SET epoch=2, last_epoch=2 WHERE person='pupil-1'; COMMIT")
        .await
        .unwrap();
    assert_eq!(
        saving.await.unwrap(),
        Err(DataError::Refused(Refusal::NotCurrent))
    );
    assert_eq!(
        observer
            .query_one("SELECT count(*) FROM applied_requests", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    assert_eq!(
        observer
            .query_one("SELECT count(*) FROM messages", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        6
    );
}

#[tokio::test]
async fn a_save_holds_the_access_row_until_its_commit() {
    let case = Case::new().await;
    let (blocker, writer, saving) = paused_save(&case).await;
    let moving = case.adapter("move").await;
    let mut moved = tokio::spawn(async move {
        moving
            .change_access(
                &World::Live,
                &person("pupil-1"),
                &AccessChange::MoveTo(wish("steps")),
                school_time(),
            )
            .await
    });
    assert!(
        waiting(&blocker, "move", &mut moved)
            .await
            .1
            .contains(&writer)
    );
    release(&blocker, SAVE_LOCK).await;
    assert!(matches!(saving.await.unwrap(), Ok(Saved::Now(_))));
    assert_eq!(moved.await.unwrap().unwrap().epoch(), epoch(2));
    let old = save(case.adapter("old-repeat").await, Visitor::new("pupil-1"));
    assert_eq!(
        old.await.unwrap(),
        Err(DataError::Refused(Refusal::NotCurrent))
    );
}

#[tokio::test]
async fn a_release_switch_fences_a_save_already_in_flight() {
    let case = Case::new().await;
    let (blocker, writer, saving) = paused_save(&case).await;
    let switcher = case.adapter("switcher").await;
    let plan = case.plan();
    let mut switching = tokio::spawn(async move {
        switcher.close_gate(&World::Live).await.unwrap();
        switcher.switch(&World::Live, &plan).await.unwrap();
        switcher.open_gate(&World::Live).await.unwrap();
    });
    assert!(
        waiting(&blocker, "switcher", &mut switching)
            .await
            .1
            .contains(&writer)
    );
    release(&blocker, SAVE_LOCK).await;
    assert!(matches!(saving.await.unwrap(), Ok(Saved::Now(_))));
    switching.await.unwrap();
    let adapter = case.adapter("after-switch").await;
    let old = Visitor::new("pupil-1");
    assert_eq!(
        save(adapter.clone(), old.clone()).await.unwrap(),
        Err(DataError::Refused(Refusal::OldRelease))
    );
    let stale = Visitor {
        release: release_id("release-2"),
        ..old
    };
    assert_eq!(
        save(adapter.clone(), stale.clone()).await.unwrap(),
        Err(DataError::Refused(Refusal::NotCurrent))
    );
    let fresh = Visitor {
        epoch: epoch(2),
        ..stale
    };
    assert!(
        matches!(save(adapter, fresh).await.unwrap(), Ok(Saved::Before(_))),
        "the committed first answer survives the switch"
    );
}

async fn load(case: &Case, stop: Arc<AtomicBool>) -> Vec<(String, JoinHandle<usize>)> {
    let barrier = Arc::new(Barrier::new(9));
    let mut workers = Vec::new();
    for number in 0..8 {
        let name = format!("load-{number}");
        let adapter = case.adapter(&name).await;
        let visitor = Visitor::new("pupil-1").sends(&name);
        let (stop, barrier) = (stop.clone(), barrier.clone());
        let task = tokio::spawn(async move {
            barrier.wait().await;
            let mut attempts = 0;
            loop {
                let result = adapter
                    .save(&visitor.arrive(), step(1), &message(), visitor.now)
                    .await;
                assert_eq!(
                    result,
                    Err(DataError::GateClosed),
                    "a queued pause must exclude later savers"
                );
                attempts += 1;
                if stop.load(Ordering::SeqCst) {
                    return attempts;
                }
            }
        });
        workers.push((name, task));
    }
    barrier.wait().await;
    workers
}

#[tokio::test]
async fn a_pause_gets_in_under_continuous_load_and_survives_a_database_crash() {
    let case = Case::new().await;
    let (blocker, writer, saving) = paused_save(&case).await;
    let closing = case.adapter("pause").await;
    let mut pause = tokio::spawn(async move { closing.close_gate(&World::Live).await });
    let (closer, blockers) = waiting(&blocker, "pause", &mut pause).await;
    assert!(blockers.contains(&writer));
    let gate_lock = advisory(&blocker, writer, "ShareLock", true).await;
    assert_eq!(
        advisory(&blocker, closer, "ExclusiveLock", false).await,
        gate_lock
    );
    let stop = Arc::new(AtomicBool::new(false));
    let mut workers = load(&case, stop.clone()).await;
    for (name, task) in &mut workers {
        let (pid, blockers) = waiting(&blocker, name, task).await;
        assert!(
            blockers.contains(&closer),
            "later shared locks must queue behind the pause"
        );
        assert_eq!(advisory(&blocker, pid, "ShareLock", false).await, gate_lock);
    }
    release(&blocker, SAVE_LOCK).await;
    let Saved::Now(answer) = saving.await.unwrap().unwrap() else {
        panic!("incumbent save must commit")
    };
    pause.await.unwrap().unwrap();
    stop.store(true, Ordering::SeqCst);
    for (_, task) in workers {
        assert!(task.await.unwrap() > 0);
    }
    drop(blocker);
    crash_postgres();
    let restarted = case.adapter("restarted").await;
    assert_eq!(restarted.gate(&World::Live).await, Ok(Gate::Closed));
    assert_eq!(
        save(restarted.clone(), Visitor::new("pupil-1"))
            .await
            .unwrap(),
        Err(DataError::GateClosed)
    );
    restarted.open_gate(&World::Live).await.unwrap();
    assert_eq!(
        save(restarted, Visitor::new("pupil-1")).await.unwrap(),
        Ok(Saved::Before(answer))
    );
}

#[tokio::test]
async fn an_interrupted_pause_leaves_the_gate_open() {
    let case = Case::new().await;
    let (blocker, writer, saving) = paused_save(&case).await;
    let closing = case.adapter("cancel-pause").await;
    let mut pause = tokio::spawn(async move { closing.close_gate(&World::Live).await });
    let (closer, blockers) = waiting(&blocker, "cancel-pause", &mut pause).await;
    assert!(blockers.contains(&writer));
    let cancelled: bool = blocker
        .query_one("SELECT pg_cancel_backend($1)", &[&closer])
        .await
        .unwrap()
        .get(0);
    assert!(cancelled);
    assert!(matches!(
        pause.await.unwrap(),
        Err(StoreError::Failed { .. })
    ));
    release(&blocker, SAVE_LOCK).await;
    saving.await.unwrap().unwrap();
    assert_eq!(
        case.adapter("after-cancel").await.gate(&World::Live).await,
        Ok(Gate::Open)
    );
}

#[tokio::test]
async fn lost_commit_and_early_read_reconcile_the_late_switch_without_reverting() {
    let case = Case::new().await;
    let observer = case.raw("observer").await;
    pause_in(&observer, "release", COMMIT_LOCK, true).await;
    let holder = hold(&observer, COMMIT_LOCK).await;
    let state = case.adapter("control").await;
    state.close_gate(&World::Live).await.unwrap();
    let proxy = CutConnection::new(case.port).await;
    let switching = case.adapter_at("lost-switch", proxy.port).await;
    let plan = case.plan();
    let request = plan.clone();
    let mut switched = tokio::spawn(async move { switching.switch(&World::Live, &request).await });
    let (switch_pid, blockers) = waiting(&observer, "lost-switch", &mut switched).await;
    assert!(
        blockers.contains(&holder),
        "the backend must be inside deferred COMMIT work"
    );
    let held = proxy.cut(switch_pid).await;
    assert!(matches!(
        switched.await.unwrap(),
        Err(SwitchError::Store(StoreError::Unknown { .. }))
    ));
    assert_eq!(
        observer
            .query_one("SELECT release FROM release", &[])
            .await
            .unwrap()
            .get::<_, String>(0),
        "release-1",
        "plain MVCC read is too early"
    );
    let reader = case.adapter("reconcile").await;
    let mut looking = tokio::spawn(async move { reader.live(&World::Live).await });
    assert!(
        waiting(&observer, "reconcile", &mut looking)
            .await
            .1
            .contains(&switch_pid),
        "live must use the switch's row lock"
    );
    release(&observer, COMMIT_LOCK).await;
    let live = looking.await.unwrap().unwrap();
    assert_eq!(live.release, plan.to);
    assert_eq!(live.last_switch, Some(plan.operation.clone()));
    held.finish().await;
    assert_eq!(
        state.switch(&World::Live, &plan).await,
        Err(SwitchError::OtherRelease)
    );
    assert_eq!(
        state.live(&World::Live).await.unwrap(),
        live,
        "OtherRelease with our own last_switch is evidence of success"
    );
    assert_switch_was_not_reverted(&state).await;
}

async fn assert_switch_was_not_reverted(state: &Postgres) {
    assert_eq!(state.gate(&World::Live).await, Ok(Gate::Closed));
    let mut actual: Vec<_> = state
        .everyone(&World::Live)
        .await
        .unwrap()
        .into_iter()
        .map(|(id, access)| (id, access.epoch()))
        .collect();
    let mut expected: Vec<_> = yours_testkit::school::School::invented()
        .people
        .into_iter()
        .map(|p| (p.id, epoch(2)))
        .collect();
    actual.sort();
    expected.sort();
    assert_eq!(
        actual, expected,
        "every person moved once; no undo or second epoch increment"
    );
}

#[tokio::test]
async fn live_takes_the_release_row_lock_even_without_a_switch_task() {
    let case = Case::new().await;
    let holder = case.raw("release-holder").await;
    holder
        .batch_execute("BEGIN; SELECT release FROM release FOR UPDATE")
        .await
        .unwrap();
    let pid: i32 = holder
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let reader = case.adapter("release-reader").await;
    let mut read = tokio::spawn(async move { reader.live(&World::Live).await });
    let observer = case.raw("release-observer").await;
    assert!(
        waiting(&observer, "release-reader", &mut read)
            .await
            .1
            .contains(&pid)
    );
    holder.batch_execute("COMMIT").await.unwrap();
    assert_eq!(
        read.await.unwrap().unwrap().release,
        release_id("release-1")
    );
}

#[tokio::test]
async fn rights_revocation_waits_for_an_authorized_save_then_blocks_its_repeat() {
    let case = Case::new().await;
    let (blocker, writer, saving) = paused_save(&case).await;
    let revoker = case.raw("revoke").await;
    let mut revoked = tokio::spawn(async move {
        revoker.execute("UPDATE classes SET teachers=array_remove(teachers, 'teacher-1') WHERE id='class-7a'", &[]).await
    });
    assert!(
        waiting(&blocker, "revoke", &mut revoked)
            .await
            .1
            .contains(&writer),
        "permission rows must stay locked through the mutation"
    );
    release(&blocker, SAVE_LOCK).await;
    assert!(matches!(saving.await.unwrap(), Ok(Saved::Now(_))));
    assert_eq!(revoked.await.unwrap().unwrap(), 1);
    assert_eq!(
        save(
            case.adapter("repeat-after-revoke").await,
            Visitor::new("pupil-1")
        )
        .await
        .unwrap(),
        Err(DataError::Refused(Refusal::AppRule))
    );
}

/// Leaves so many sessions of `pupil-1`, the first one the oldest.
async fn leave_sessions(sql: &tokio_postgres::Client, count: i32) {
    let until = i64::try_from(school_time().seconds()).unwrap();
    sql.execute(
        "INSERT INTO sessions SELECT 'old-' || n, 'pupil-1', $2::bigint + n FROM generate_series(1, $1::integer) n",
        &[&count, &until],
    )
    .await
    .unwrap();
}

async fn sessions(sql: &tokio_postgres::Client) -> i64 {
    let count = sql.query_one("SELECT count(*) FROM sessions", &[]).await;
    count.unwrap().get(0)
}

fn new_session(name: &str) -> Session {
    Session {
        key: Secret::new(name.to_owned()),
        person: person("pupil-1"),
        until: school_time().plus(7 * 24 * 60 * 60),
    }
}

/// Another sign-in of the same person can be deleting the same sessions, and stand still.
#[tokio::test]
async fn a_sign_in_waits_for_no_other_one_of_the_same_person() {
    let case = Case::new().await;
    let (other, observer) = (case.raw("other").await, case.raw("observer").await);
    leave_sessions(&observer, 10_010).await;
    other
        .batch_execute("BEGIN; DELETE FROM sessions WHERE key IN ('old-1', 'old-2')")
        .await
        .unwrap();
    // If it waited, it would give up after ten seconds and fail.
    let store = case.adapter("sign-in").await;
    store.add_session(&new_session("first")).await.unwrap();
    assert_eq!(
        sessions(&observer).await,
        10_002,
        "with the two that are held"
    );
    other.batch_execute("COMMIT").await.unwrap();
    assert_eq!(sessions(&observer).await, 10_000);

    let at_once = Arc::new(Barrier::new(8));
    let signing_in = (0..8).map(|number| {
        let (store, at_once) = (store.clone(), at_once.clone());
        tokio::spawn(async move {
            at_once.wait().await;
            store
                .add_session(&new_session(&format!("at once {number}")))
                .await
        })
    });
    for one in signing_in.collect::<Vec<_>>() {
        one.await.unwrap().unwrap();
    }
    store.add_session(&new_session("last")).await.unwrap();
    assert_eq!(sessions(&observer).await, 10_000);
}

/// Otherwise somebody could be signed out by a sign-in that never was.
#[tokio::test]
async fn a_sign_in_that_fails_ends_no_session() {
    let case = Case::new().await;
    let sql = case.raw("observer").await;
    leave_sessions(&sql, 10_000).await;
    sql.batch_execute(
        "CREATE FUNCTION vx_fail() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'planned'; END $$;
         CREATE TRIGGER vx_fail BEFORE INSERT ON sessions FOR EACH ROW EXECUTE FUNCTION vx_fail()",
    )
    .await
    .unwrap();
    let store = case.adapter("sign-in").await;
    let failed = store.add_session(&new_session("new")).await;
    assert!(
        matches!(failed, Err(StoreError::Failed { .. })),
        "{failed:?}"
    );
    assert_eq!(sessions(&sql).await, 10_000);
}

/// The triggers of `apps/control/tests/kill-switch-live.sh`, and the lock that they wait for.
const KILL_BEFORE: &str = include_str!("../../../../../apps/control/tests/kill_switch/before.sql");
const KILL_AFTER: &str = include_str!("../../../../../apps/control/tests/kill_switch/after.sql");
const KILL_LOCK: i64 = 8_800_001;

async fn row(observer: &tokio_postgres::Client) -> (String, bool) {
    let row = "SELECT release, open FROM release, gate";
    let row = observer.query_one(row, &[]).await.unwrap();
    (row.get(0), row.get(1))
}

#[tokio::test]
async fn a_kill_that_is_held_before_the_mark_leaves_the_old_release() {
    let case = Case::new().await;
    let observer = case.raw("observer").await;
    observer.batch_execute(KILL_BEFORE).await.unwrap();
    let holder = hold(&observer, KILL_LOCK).await;
    let state = case.adapter("control").await;
    // Only the switch is held, and none of the steps before it.
    state.close_gate(&World::Live).await.unwrap();
    let proxy = CutConnection::new(case.port).await;
    let killed = case.adapter_at("killed", proxy.port).await;
    let plan = case.plan();
    let mut switching = tokio::spawn(async move { killed.switch(&World::Live, &plan).await });
    let (backend, blockers) = waiting(&observer, "killed", &mut switching).await;
    assert!(blockers.contains(&holder));
    assert_eq!(row(&observer).await, ("release-1".to_owned(), false));
    let held = proxy.cut(backend).await;
    assert!(switching.await.unwrap().is_err());
    // The relay ends too, as the connection of a killed program does.
    held.finish().await;
    release(&observer, KILL_LOCK).await;
    let live = state.live(&World::Live).await.unwrap();
    assert_eq!(
        (live.release, live.last_switch),
        (release_id("release-1"), None)
    );
}

#[tokio::test]
async fn a_kill_that_is_held_after_the_mark_leaves_the_new_release_and_a_closed_gate() {
    let case = Case::new().await;
    let observer = case.raw("observer").await;
    observer.batch_execute(KILL_AFTER).await.unwrap();
    let holder = hold(&observer, KILL_LOCK).await;
    let state = case.adapter("control").await;
    // While the old release is live, the gate opens as always. The switch itself is not held either.
    state.close_gate(&World::Live).await.unwrap();
    state.open_gate(&World::Live).await.unwrap();
    state.close_gate(&World::Live).await.unwrap();
    let plan = case.plan();
    state.switch(&World::Live, &plan).await.unwrap();
    let proxy = CutConnection::new(case.port).await;
    let killed = case.adapter_at("killed", proxy.port).await;
    let mut opening = tokio::spawn(async move { killed.open_gate(&World::Live).await });
    let (backend, blockers) = waiting(&observer, "killed", &mut opening).await;
    assert!(blockers.contains(&holder));
    assert_eq!(row(&observer).await, ("release-2".to_owned(), false));
    let held = proxy.cut(backend).await;
    assert!(opening.await.unwrap().is_err());
    held.finish().await;
    release(&observer, KILL_LOCK).await;
    let live = state.live(&World::Live).await.unwrap();
    assert_eq!(
        (live.release, live.last_switch),
        (plan.to, Some(plan.operation))
    );
    assert_eq!(state.gate(&World::Live).await, Ok(Gate::Closed));
    // What the next start of `control` does: nobody has the lock any more.
    state.open_gate(&World::Live).await.unwrap();
    assert_eq!(state.gate(&World::Live).await, Ok(Gate::Open));
}
