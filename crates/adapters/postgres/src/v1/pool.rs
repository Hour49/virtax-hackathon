//! The connections to one world's database, and the only way to run a transaction on them.
//!
//! SQL is always `&'static str`, so data can reach a query only as a parameter.

use super::worlds::{Login, Tunnel, Tunnels};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, oneshot};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until, timeout, timeout_at};
use tokio_postgres::error::{Severity, SqlState};
use tokio_postgres::types::{FromSql, ToSql};
use tokio_postgres::{Client, Config, Error, NoTls, Row};
use yours_core::ids::MachineId;
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;

/// How our connections are called in the server's list.
const NAME: &str = "data-service";
/// Saves that wait for a lock hold a connection each. The next one in line gets a free one, so a
/// pause gets its connection however many saves keep coming.
const MOST_CONNECTIONS: usize = 16;
/// How long we wait for any one answer. It is longer than the server's own limit, so that usually
/// the server says what happened.
const ANSWER_LIMIT: Duration = Duration::from_secs(15);
/// The pause before the next try, while a database starts.
const ASK_AGAIN: Duration = Duration::from_millis(100);
/// A transaction whose client is gone must end before `statement_timeout` ends the one that waits
/// for its lock: then `live` still gets its answer. A commit must be on disk before we say so.
const SESSION: &str = "SET statement_timeout = '10s';
    SET idle_in_transaction_session_timeout = '5s';
    SET synchronous_commit = on";

/// Each statement sees what was committed before it. That is why a lock and the read that needs it
/// are two statements.
const WRITE: &str = "BEGIN ISOLATION LEVEL READ COMMITTED READ WRITE";
/// All statements see the same moment, so a right and the data it opens belong together.
const READ: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY";

pub type Param<'a> = &'a (dyn ToSql + Sync);

pub struct Pool {
    way: Way,
    open: Mutex<Open>,
    room: Arc<Semaphore>,
}

#[derive(Clone)]
enum Way {
    Settings(Config),
    Machine {
        tunnels: Arc<dyn Tunnels>,
        machine: MachineId,
        login: Config,
    },
}

#[derive(Default)]
struct Open {
    idle: Vec<Connection>,
    /// One for each connection, from before it is opened. Ending it cuts the connection off, and
    /// what runs on it gets its error at once.
    tasks: JoinSet<()>,
    is_closed: bool,
}

/// One transaction. If it is dropped before its end, its connection is closed, and the server
/// undoes it.
pub struct Tx {
    connection: Connection,
    pool: Arc<Pool>,
}

struct Connection {
    client: Client,
    place: Place,
    /// Dropped with the client, so that the task of the connection knows.
    _in_use: oneshot::Sender<()>,
}

/// One of the `MOST_CONNECTIONS`, or empty while the connection is idle. The task of the connection has it
/// too: without a client, the server still has the connection until its last statement has an answer.
#[derive(Clone)]
struct Place(Arc<Mutex<Option<OwnedSemaphorePermit>>>);

impl Place {
    fn new(taken: OwnedSemaphorePermit) -> Self {
        Self(Arc::new(Mutex::new(Some(taken))))
    }

    fn put(&self, taken: Option<OwnedSemaphorePermit>) -> Option<OwnedSemaphorePermit> {
        let mut place = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut place, taken)
    }
}

pub fn failed(what: &str, why: &str) -> StoreError {
    StoreError::Failed {
        why: format!("{what}: {why}"),
    }
}

pub fn damaged(what: impl std::fmt::Display) -> StoreError {
    StoreError::Damaged {
        why: what.to_string(),
    }
}

/// The code only: the server's text can hold people's data, and this ends up in the log.
fn reason(error: &Error) -> String {
    match error.code() {
        Some(code) => format!("SQLSTATE {}", code.code()),
        None => error.to_string(),
    }
}

/// Is it about the statement itself, so that the same one fails again? The classes are those of Postgres's
/// Appendix A that speak of the connection, of a transaction that others got in the way of, of the server's
/// room, its operator, its files and its own faults. The two codes say that somebody else holds the object.
fn is_refusal(severity: Option<Severity>, code: Option<&SqlState>) -> bool {
    // The others end the connection.
    let (Some(Severity::Error), Some(code)) = (severity, code) else {
        return false;
    };
    let code = code.code();
    let not_its_fault = ["08", "40", "53", "57", "58", "F0", "XX", "55006", "55P03"];
    !not_its_fault.iter().any(|begins| code.starts_with(begins))
}

fn severity(error: &Error) -> Option<Severity> {
    error
        .as_db_error()
        .and_then(|error| error.parsed_severity())
}

/// Did the commit happen? "No" only if the server says so and goes on. A server that shuts down, a
/// cancelled commit and a broken connection leave it open.
fn commit_error(severity: Option<Severity>, code: Option<&SqlState>, why: String) -> StoreError {
    if severity == Some(Severity::Error) && code != Some(&SqlState::QUERY_CANCELED) {
        failed("commit", &why)
    } else {
        StoreError::Unknown { why }
    }
}

pub fn get<'a, T: FromSql<'a>>(row: &'a Row, column: &str) -> Result<T, StoreError> {
    row.try_get(column)
        .map_err(|error| damaged(format!("{column}: {}", reason(&error))))
}

/// Our numbers are far below the limit of the database's.
pub fn number(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| failed("number", "too large"))
}

impl Pool {
    /// The settings are a secret, so an error does not repeat them.
    pub fn new(settings: &Secret<String>) -> Result<Self, StoreError> {
        let mut config: Config = settings
            .expose()
            .parse()
            .map_err(|_| failed("settings", "not a connection string"))?;
        config.connect_timeout(ANSWER_LIMIT);
        Ok(Self::by(Way::Settings(config)))
    }

    /// Nothing is opened yet.
    pub fn in_machine(tunnels: Arc<dyn Tunnels>, machine: &MachineId, by: &Login) -> Self {
        let mut login = Config::new();
        login
            .user(&by.user)
            .password(by.password.expose())
            .dbname(&by.database)
            .application_name(NAME);
        let machine = machine.clone();
        Self::by(Way::Machine {
            tunnels,
            machine,
            login,
        })
    }

    fn by(way: Way) -> Self {
        Self {
            way,
            open: Mutex::default(),
            room: Arc::new(Semaphore::new(MOST_CONNECTIONS)),
        }
    }

    pub fn is_same_database(&self, other: &Self) -> bool {
        let place = |config: &Config| {
            let hosts = (config.get_hosts().to_vec(), config.get_hostaddrs().to_vec());
            let name = config.get_dbname().or(config.get_user());
            (hosts, config.get_ports().to_vec(), name.map(str::to_owned))
        };
        match (&self.way, &other.way) {
            (Way::Settings(one), Way::Settings(other)) => place(one) == place(other),
            (Way::Machine { machine: one, .. }, Way::Machine { machine: other, .. }) => {
                one == other
            }
            _ => false,
        }
    }

    fn open(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cuts off what runs. Whoever waits gets their turn then, and is turned away. It doesn't wait
    /// for the server, which may be gone. Done when none of our connections is left.
    pub async fn close(&self) {
        let mut tasks = {
            let mut open = self.open();
            open.is_closed = true;
            open.idle.clear();
            std::mem::take(&mut open.tasks)
        };
        tasks.shutdown().await;
    }

    /// A machine runs before the database in it answers. Done when it does. An error if it said no,
    /// or if the time is over.
    pub async fn answers(&self, limit: Duration) -> Result<(), StoreError> {
        let end = Instant::now() + limit;
        let mut last = failed("connect", "no answer in time");
        while Instant::now() < end {
            match timeout_at(end, self.client()).await {
                Ok(Ok(connection)) => {
                    self.give_back(connection);
                    return Ok(());
                }
                Ok(Err(no)) if no.is_final => return Err(no.error),
                Ok(Err(not_yet)) => last = not_yet.error,
                Err(_) => break,
            }
            sleep_until(end.min(Instant::now() + ASK_AGAIN)).await;
        }
        Err(last)
    }

    /// Only a connection whose transaction has ended.
    fn give_back(&self, connection: Connection) {
        let place = connection.place.put(None);
        self.open().idle.push(connection);
        // After it, or whoever gets the place finds no idle connection and opens one more.
        drop(place);
    }

    async fn client(&self) -> Result<Connection, NotOpened> {
        let taken = timeout(ANSWER_LIMIT, self.room.clone().acquire_owned()).await;
        let Ok(Ok(taken)) = taken else {
            return Err(NotOpened::not_yet(failed("begin", "no connection is free")));
        };
        let opened = {
            let mut open = self.open();
            if open.is_closed {
                return Err(NotOpened::no(cut_off()));
            }
            while let Some(connection) = open.idle.pop() {
                if !connection.client.is_closed() {
                    connection.place.put(Some(taken));
                    return Ok(connection);
                }
            }
            while open.tasks.try_join_next().is_some() {}
            let (opens, opened) = oneshot::channel();
            let place = Place::new(taken);
            open.tasks.spawn(self.way.clone().serve(opens, place));
            opened
        };
        let connection = opened.await.map_err(|_| NotOpened::no(cut_off()))??;
        let session = answer("connect", connection.client.batch_execute(SESSION)).await;
        session.map_err(NotOpened::not_yet)?;
        Ok(connection)
    }

    pub async fn write(self: &Arc<Self>) -> Result<Tx, StoreError> {
        self.begin(WRITE).await
    }

    pub async fn read(self: &Arc<Self>) -> Result<Tx, StoreError> {
        self.begin(READ).await
    }

    async fn begin(self: &Arc<Self>, begin: &'static str) -> Result<Tx, StoreError> {
        let connection = waits_for("connection", self.client()).await;
        let tx = Tx {
            connection: connection.map_err(|no| no.error)?,
            pool: self.clone(),
        };
        tx.batch("begin", begin).await?;
        Ok(tx)
    }
}

type Opens = oneshot::Sender<Result<Connection, NotOpened>>;

struct NotOpened {
    error: StoreError,
    /// The database is there and refused us, so asking again gives the same.
    is_final: bool,
}

impl NotOpened {
    fn no(error: StoreError) -> Self {
        let is_final = true;
        Self { error, is_final }
    }

    fn not_yet(error: StoreError) -> Self {
        let is_final = false;
        Self { error, is_final }
    }
}

async fn connecting<T>(call: impl Future<Output = Result<T, Error>>) -> Result<T, NotOpened> {
    let answer = timeout(ANSWER_LIMIT, call).await;
    let answer = answer.map_err(|_| NotOpened::not_yet(failed("connect", "no answer in time")))?;
    answer.map_err(|error| {
        let is_starting = error.code() == Some(&SqlState::CANNOT_CONNECT_NOW);
        NotOpened {
            error: failed("connect", &reason(&error)),
            is_final: error.code().is_some() && !is_starting,
        }
    })
}

impl Way {
    /// One connection, from its first byte to its last. It ends with its client. What goes wrong on
    /// it, the client's next call reports.
    async fn serve(self, opens: Opens, place: Place) {
        match self {
            Self::Settings(config) => {
                hand_over(connecting(config.connect(NoTls)).await, opens, place).await;
            }
            Self::Machine {
                tunnels,
                machine,
                login,
            } => {
                let tunnel = timeout(ANSWER_LIMIT, tunnels.open(&machine)).await;
                let in_time =
                    tunnel.unwrap_or_else(|_| Err(failed("connect", "no way in in time")));
                let connected = match in_time {
                    Ok(tunnel) => {
                        connecting(login.connect_raw::<Box<dyn Tunnel>, _>(tunnel, NoTls)).await
                    }
                    Err(error) => Err(NotOpened::not_yet(error)),
                };
                hand_over(connected, opens, place).await;
            }
        }
    }
}

async fn hand_over(
    connected: Result<(Client, impl Future<Output = Result<(), Error>>), NotOpened>,
    opens: Opens,
    place: Place,
) {
    match connected {
        Ok((client, connection)) => {
            let (_in_use, is_dropped) = oneshot::channel();
            let ours = Connection {
                client,
                place: place.clone(),
                _in_use,
            };
            // If nobody wants it any more, the client is dropped here, and that ends it.
            let _ = opens.send(Ok(ours));
            let mut connection = std::pin::pin!(connection);
            tokio::select! {
                _ = &mut connection => {}
                // It goes on until the server has answered what still runs. A server that never does must not
                // keep the place.
                _ = is_dropped => { let _ = timeout(ANSWER_LIMIT, connection).await; }
            }
        }
        Err(error) => {
            let _ = opens.send(Err(error));
        }
    }
}

/// The world has another database now, or none.
fn cut_off() -> StoreError {
    failed("database", "the world was moved away from it")
}

/// If the caller gives this call up, its span says what it waited for (spec 02, "A read has 1.5 seconds").
/// Not before: a line in the log shows every value that a field has had.
async fn waits_for<T>(what: &'static str, call: impl Future<Output = T>) -> T {
    struct GivenUp(Option<&'static str>);
    impl Drop for GivenUp {
        fn drop(&mut self) {
            if let Some(what) = self.0 {
                tracing::Span::current().record("waits_for", what);
            }
        }
    }
    let mut given_up = GivenUp(Some(what));
    let answer = call.await;
    given_up.0 = None;
    answer
}

/// For everything before a commit: without one, nothing changed.
async fn answer<T>(
    what: &str,
    call: impl Future<Output = Result<T, Error>>,
) -> Result<T, StoreError> {
    match timeout(ANSWER_LIMIT, call).await {
        Ok(Ok(answer)) => Ok(answer),
        Ok(Err(error)) => Err(failed(what, &reason(&error))),
        Err(_) => Err(failed(what, "no answer in time")),
    }
}

/// As `answer`, for the changes of a release: it also says if the fault is theirs.
async fn verdict<T>(
    what: &str,
    call: impl Future<Output = Result<T, Error>>,
) -> Result<T, StoreError> {
    let mut is_refused = false;
    let answered = answer(what, async {
        let answered = call.await;
        if let Err(error) = &answered {
            is_refused = is_refusal(severity(error), error.code());
        }
        answered
    });
    answered.await.map_err(|error| match error {
        StoreError::Failed { why } if is_refused => StoreError::Refused { why },
        StoreError::Failed { .. }
        | StoreError::Refused { .. }
        | StoreError::Unknown { .. }
        | StoreError::Damaged { .. } => error,
    })
}

impl Tx {
    /// `what` names the step in an error.
    pub async fn rows(
        &self,
        what: &str,
        sql: &'static str,
        params: &[Param<'_>],
    ) -> Result<Vec<Row>, StoreError> {
        let rows = answer(what, self.connection.client.query(sql, params));
        waits_for("statement", rows).await
    }

    pub async fn row(
        &self,
        what: &str,
        sql: &'static str,
        params: &[Param<'_>],
    ) -> Result<Option<Row>, StoreError> {
        Ok(self.rows(what, sql, params).await?.into_iter().next())
    }

    /// How many rows it changed.
    pub async fn run(
        &self,
        what: &str,
        sql: &'static str,
        params: &[Param<'_>],
    ) -> Result<u64, StoreError> {
        let changed = answer(what, self.connection.client.execute(sql, params));
        waits_for("statement", changed).await
    }

    /// Several statements, without parameters.
    pub async fn batch(&self, what: &str, sql: &'static str) -> Result<(), StoreError> {
        let done = answer(what, self.connection.client.batch_execute(sql));
        waits_for("statement", done).await
    }

    /// As `run`, for a change of a release.
    pub async fn run_change(
        &self,
        what: &str,
        sql: &'static str,
        params: &[Param<'_>],
    ) -> Result<u64, StoreError> {
        verdict(what, self.connection.client.execute(sql, params)).await
    }

    /// As `batch`, for a change of a release.
    pub async fn batch_change(&self, what: &str, sql: &'static str) -> Result<(), StoreError> {
        verdict(what, self.connection.client.batch_execute(sql)).await
    }

    /// Commits what went well, and undoes the rest.
    pub async fn finish<T, E: From<StoreError>>(self, result: Result<T, E>) -> Result<T, E> {
        match result {
            Ok(value) => {
                self.commit_until(Instant::now() + ANSWER_LIMIT).await?;
                Ok(value)
            }
            Err(error) => {
                self.undo().await;
                Err(error)
            }
        }
    }

    /// Before `end`, or not at all: without time left it sends nothing, and the server undoes the
    /// transaction. Once the commit is sent, no answer by then means that it may have happened.
    pub async fn commit_until(self, end: Instant) -> Result<(), StoreError> {
        if Instant::now() >= end {
            return Err(failed("commit", "no time is left"));
        }
        // Nothing can be sent any more, so the server undoes it.
        if self.connection.client.is_closed() {
            return Err(failed("commit", "the connection was cut off before it"));
        }
        match timeout_at(end, self.connection.client.batch_execute("COMMIT")).await {
            Ok(Ok(())) => {
                self.give_back();
                Ok(())
            }
            Ok(Err(error)) => {
                let severity = severity(&error);
                Err(commit_error(severity, error.code(), reason(&error)))
            }
            Err(_) => Err(StoreError::Unknown {
                why: "no answer to the commit in time".to_owned(),
            }),
        }
    }

    /// Ends a transaction that changed nothing, or should not have. If even this fails, closing the
    /// connection does the same.
    pub async fn undo(self) {
        if self.batch("undo", "ROLLBACK").await.is_ok() {
            self.give_back();
        }
    }

    fn give_back(self) {
        self.pool.give_back(self.connection);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::pin::pin;
    use std::task::{Context, Waker};

    /// Otherwise somebody who looks for reads that waited for a connection finds every one.
    #[test]
    fn a_span_has_only_what_was_given_up_and_not_what_got_its_answer() {
        let (mut log, writer) = std::io::pipe().unwrap();
        let subscriber = tracing_subscriber::fmt().with_ansi(false);
        let subscriber = subscriber.with_writer(Arc::new(writer)).finish();
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("read", waits_for = tracing::field::Empty);
            span.in_scope(|| {
                let mut context = Context::from_waker(Waker::noop());
                let answered = pin!(waits_for("connection", async {}));
                assert!(answered.poll(&mut context).is_ready());
                {
                    let given_up = pin!(waits_for("statement", std::future::pending::<()>()));
                    assert!(given_up.poll(&mut context).is_pending());
                }
                tracing::info!("given up");
            });
        });
        let mut lines = String::new();
        log.read_to_string(&mut lines).unwrap();
        assert_eq!(lines.matches("waits_for").count(), 1, "{lines}");
        assert!(lines.contains("waits_for=\"statement\""), "{lines}");
    }

    /// A call can have its turn already when the world is moved.
    #[tokio::test]
    async fn a_closed_pool_opens_no_connection() {
        // Port 1 answers nobody, and that would be another error.
        let settings = Secret::new("host=127.0.0.1 port=1 user=app".to_owned());
        let pool = Pool::new(&settings).unwrap();
        pool.close().await;
        let client = pool.client().await.map(|_| "a connection");
        assert_eq!(client.map_err(|no| no.error), Err(cut_off()));
    }

    #[test]
    fn only_an_answer_about_the_change_refuses_it() {
        let error = Some(Severity::Error);
        for (severity, code, is_refused) in [
            (error, Some("42P01"), true),
            (error, Some("23505"), true),
            (error, Some("22001"), true),
            (error, Some("P0001"), true),
            // Too many columns: the server has room, and still can't do it.
            (error, Some("54011"), true),
            (error, Some("08006"), false),
            (error, Some("40001"), false),
            (error, Some("40P01"), false),
            (error, Some("53100"), false),
            (error, Some("57014"), false),
            (error, Some("58030"), false),
            (error, Some("XX000"), false),
            (error, Some("55006"), false),
            (error, Some("55P03"), false),
            (error, Some("55000"), true),
            (Some(Severity::Fatal), Some("57P01"), false),
            (Some(Severity::Fatal), Some("42P01"), false),
            (Some(Severity::Panic), Some("42P01"), false),
            (None, Some("42P01"), false),
            (None, None, false),
        ] {
            let state = code.map(SqlState::from_code);
            let refused = is_refusal(severity, state.as_ref());
            assert_eq!(refused, is_refused, "{severity:?} {code:?}");
        }
    }

    #[test]
    fn only_a_server_that_goes_on_can_say_that_a_commit_failed() {
        let error = Some(Severity::Error);
        for (severity, code, is_known) in [
            (error, Some(SqlState::UNIQUE_VIOLATION), true),
            (error, Some(SqlState::T_R_SERIALIZATION_FAILURE), true),
            (error, Some(SqlState::QUERY_CANCELED), false),
            (Some(Severity::Fatal), Some(SqlState::ADMIN_SHUTDOWN), false),
            (Some(Severity::Panic), Some(SqlState::DISK_FULL), false),
            (None, None, false),
        ] {
            let answer = commit_error(severity, code.as_ref(), "why".to_owned());
            assert_eq!(
                matches!(answer, StoreError::Failed { .. }),
                is_known,
                "{severity:?} {code:?}"
            );
        }
    }
}
