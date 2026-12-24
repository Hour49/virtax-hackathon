//! A second reader's tests of #234: what happens to the connection of a read that is dropped while it waits.
//! Written by reading: not compiled and not run yet on 24 December 2026, 17:15.
//! Between the pool and the real server stands a valve that can keep the server's answers back.
//!
//! `VX_PG_PORT=<port> cargo test -p yours-adapter-postgres --lib read_slow -- --ignored`

use super::pool::Pool;
use super::tests::{connect, database, machine};
use super::*;
use std::io;
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio_postgres::Client;

/// Shut, nothing that the server says arrives. What we say still goes out.
#[derive(Default)]
struct Valve {
    state: Mutex<(bool, Vec<Waker>)>,
    opened: AtomicUsize,
}

impl Valve {
    fn shut(&self) {
        self.state.lock().unwrap().0 = true;
    }

    fn open(&self) {
        let mut state = self.state.lock().unwrap();
        state.0 = false;
        for waker in state.1.drain(..) {
            waker.wake();
        }
    }
}

struct Piped {
    stream: TcpStream,
    valve: Arc<Valve>,
}

impl AsyncRead for Piped {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let mut state = self.valve.state.lock().unwrap();
        if state.0 {
            state.1.push(context.waker().clone());
            return Poll::Pending;
        }
        drop(state);
        Pin::new(&mut self.stream).poll_read(context, into)
    }
}

impl AsyncWrite for Piped {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(context, bytes)
    }
    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }
}

struct Way {
    port: u16,
    valve: Arc<Valve>,
}

impl Tunnels for Way {
    fn open<'a>(&'a self, _: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            let stream = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
            self.valve.opened.fetch_add(1, Ordering::SeqCst);
            let valve = self.valve.clone();
            Ok(Box::new(Piped { stream, valve }) as Box<dyn Tunnel>)
        })
    }

    fn login(&self, _: &MachineId) -> Result<Login, StoreError> {
        unreachable!("the pool gets its login at the start")
    }
}

struct Stage {
    pool: Arc<Pool>,
    valve: Arc<Valve>,
    sql: Client,
    /// Never in a transaction: within one, the server repeats its first look at `pg_stat_activity`.
    looks: Client,
}

async fn stage() -> Stage {
    let settings = database().await;
    let of = |name: &str| {
        let mut parts = settings.split(' ');
        parts
            .find_map(|part| Some(part.strip_prefix(name)?.to_owned()))
            .unwrap()
    };
    let valve = Arc::new(Valve::default());
    let way = Way {
        port: of("port=").parse().unwrap(),
        valve: valve.clone(),
    };
    let login = Login {
        user: "postgres".to_owned(),
        password: Secret::new("synthetic".to_owned()),
        database: of("dbname="),
    };
    let pool = Arc::new(Pool::in_machine(
        Arc::new(way),
        &machine("machine-1"),
        &login,
    ));
    let sql = connect(&settings).await;
    sql.batch_execute("CREATE TABLE notes (text TEXT)")
        .await
        .unwrap();
    let looks = connect(&settings).await;
    Stage {
        pool,
        valve,
        sql,
        looks,
    }
}

const OURS: &str = "datname = current_database() AND application_name = 'data-service'";

impl Stage {
    async fn ours(&self, and: &str) -> i64 {
        let query = format!("SELECT count(*) FROM pg_stat_activity WHERE {OURS} AND {and}");
        super::tests::count(&self.looks, &query).await
    }

    /// The backend of a read that ends well, and whether the server says that nothing is left of another one.
    async fn reads(&self) -> i32 {
        let tx = self.pool.read().await.unwrap();
        let ask = "SELECT pg_backend_pid(), current_setting('yours.person', true) IS NOT NULL
            AND current_setting('yours.person', true) <> ''";
        let row = tx.row("look", ask, &[]).await.unwrap().unwrap();
        let (pid, has_old): (i32, bool) = (row.get(0), row.get(1));
        assert!(!has_old, "a setting of the read before is still there");
        tx.undo().await;
        pid
    }

    async fn until(&self, and: &str, wanted: i64) {
        while self.ours(and).await != wanted {
            tokio::task::yield_now().await;
        }
    }
}

/// Polls until our bytes are on their way and the call waits for the server.
async fn starts<T>(call: &mut Pin<Box<impl Future<Output = T>>>) {
    for _ in 0..50 {
        let is_ready =
            std::future::poll_fn(|context| Poll::Ready(call.as_mut().poll(context).is_ready()))
                .await;
        assert!(!is_ready, "it did not wait");
        tokio::task::yield_now().await;
    }
}

#[derive(Debug, Clone, Copy)]
enum In {
    Begin,
    Statement,
    End,
}

/// The three places of the orchestrator's question. The dropped connection must never come back, and the
/// server must be left without its transaction.
async fn dropped_in(place: In) {
    {
        let stage = stage().await;
        let first = stage.reads().await;
        // The same connection is used again as long as nothing goes wrong. Otherwise the rest shows nothing.
        assert_eq!(stage.reads().await, first, "{place:?}");
        match place {
            In::Begin => {
                stage.valve.shut();
                let mut begins = Box::pin(stage.pool.read());
                starts(&mut begins).await;
                drop(begins);
            }
            In::Statement => {
                let tx = stage.pool.read().await.unwrap();
                tx.rows(
                    "whose",
                    "SELECT set_config('yours.person', 'pupil-1', false)",
                    &[],
                )
                .await
                .unwrap();
                stage.valve.shut();
                let mut asks = Box::pin(async move {
                    tx.rows("read", "SELECT text FROM notes", &[])
                        .await
                        .map(|_| ())
                });
                starts(&mut asks).await;
                drop(asks);
            }
            In::End => {
                let tx = stage.pool.read().await.unwrap();
                tx.rows(
                    "whose",
                    "SELECT set_config('yours.person', 'pupil-1', false)",
                    &[],
                )
                .await
                .unwrap();
                stage.valve.shut();
                let mut ends = Box::pin(tx.undo());
                starts(&mut ends).await;
                drop(ends);
            }
        }
        stage.valve.open();
        let next = stage.reads().await;
        assert_ne!(
            next, first,
            "{place:?}: the dropped connection is used again"
        );
        stage.until(&format!("pid = {first}"), 0).await;
        assert_eq!(
            stage.ours("state LIKE 'idle in transaction%'").await,
            0,
            "{place:?}"
        );
        assert_eq!(stage.valve.opened.load(Ordering::SeqCst), 2, "{place:?}");
    }
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn dropped_while_it_begins() {
    dropped_in(In::Begin).await;
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn dropped_while_a_statement_runs() {
    dropped_in(In::Statement).await;
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn dropped_while_its_transaction_ends() {
    dropped_in(In::End).await;
}

/// "The data service opens at most 16 connections" (infra/images/postgres/postgresql.conf, which allows 30).
/// A read that is given up frees its place at once. Its connection stays until its statement has an answer.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn reads_that_are_given_up_keep_the_limit_of_sixteen_connections() {
    let stage = stage().await;
    stage
        .sql
        .batch_execute("BEGIN; LOCK TABLE notes IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let mut seen = Vec::new();
    for round in 1..=3 {
        let mut reads = Vec::new();
        for _ in 0..16 {
            let pool = stage.pool.clone();
            reads.push(tokio::spawn(async move {
                let tx = pool.read().await?;
                tx.rows("read", "SELECT text FROM notes", &[])
                    .await
                    .map(|_| ())
            }));
        }
        // Once as many as may run wait for the lock, these reads are given up, as after 1.5 seconds. If places
        // are kept for the earlier ones, no new one gets there, so the look ends after three seconds. All three
        // rounds are over before the server's own limit of 10 seconds ends a statement.
        let all = async {
            while stage.ours("wait_event_type = 'Lock'").await < 16 * round {
                tokio::task::yield_now().await;
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(3), all).await;
        for read in &reads {
            read.abort();
        }
        for read in reads {
            let _ = read.await;
        }
        seen.push(stage.ours("true").await);
    }
    // Only said, not asserted: what a save meets now, whose place in the pool is free.
    let save = tokio::time::timeout(Duration::from_secs(3), stage.pool.write()).await;
    let save = save.map(|tx| tx.map(|_| "begins"));
    eprintln!("connections after each round: {seen:?}; a save now: {save:?}");
    stage.sql.batch_execute("ROLLBACK").await.unwrap();
    assert_eq!(
        seen[0], 16,
        "the first round has to fill the pool, or the rest shows nothing"
    );
    assert!(
        seen.iter().all(|open| *open <= 16),
        "our connections on the server after each round: {seen:?}"
    );
}
