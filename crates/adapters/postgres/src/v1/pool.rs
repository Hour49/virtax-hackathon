//! The connections to one world's database, and the only way to run a transaction on them.
//!
//! SQL is always `&'static str`, so data can reach a query only as a parameter.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant, timeout, timeout_at};
use tokio_postgres::error::{Severity, SqlState};
use tokio_postgres::types::{FromSql, ToSql};
use tokio_postgres::{Client, Config, Error, NoTls, Row};
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;

/// Saves that wait for a lock hold a connection each. The next one in line gets a free one, so a
/// pause gets its connection however many saves keep coming.
const MOST_CONNECTIONS: usize = 16;
/// How long we wait for any one answer. It is longer than the server's own limit, so that usually
/// the server says what happened.
const ANSWER_LIMIT: Duration = Duration::from_secs(15);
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
    config: Config,
    idle: Mutex<Vec<Client>>,
    room: Arc<Semaphore>,
}

/// One transaction. If it is dropped before its end, its connection is closed, and the server
/// undoes it.
pub struct Tx {
    client: Client,
    pool: Arc<Pool>,
    _room: OwnedSemaphorePermit,
}

fn failed(what: &str, why: &str) -> StoreError {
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
        Ok(Self {
            config,
            idle: Mutex::default(),
            room: Arc::new(Semaphore::new(MOST_CONNECTIONS)),
        })
    }

    pub fn is_same_database(&self, other: &Self) -> bool {
        let place = |pool: &Self| {
            let config = &pool.config;
            let hosts = (config.get_hosts().to_vec(), config.get_hostaddrs().to_vec());
            let name = config.get_dbname().or(config.get_user());
            (hosts, config.get_ports().to_vec(), name.map(str::to_owned))
        };
        place(self) == place(other)
    }

    fn idle(&self) -> MutexGuard<'_, Vec<Client>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn client(&self) -> Result<Client, StoreError> {
        while let Some(client) = { self.idle().pop() } {
            if !client.is_closed() {
                return Ok(client);
            }
        }
        let connect = async {
            let (client, connection) = self.config.connect(NoTls).await?;
            // It ends with the client. What goes wrong on it, the client's next call reports.
            tokio::spawn(connection);
            client.batch_execute(SESSION).await?;
            Ok(client)
        };
        answer("connect", connect).await
    }

    pub async fn write(self: &Arc<Self>) -> Result<Tx, StoreError> {
        self.begin(WRITE).await
    }

    pub async fn read(self: &Arc<Self>) -> Result<Tx, StoreError> {
        self.begin(READ).await
    }

    async fn begin(self: &Arc<Self>, begin: &'static str) -> Result<Tx, StoreError> {
        let room = timeout(ANSWER_LIMIT, self.room.clone().acquire_owned()).await;
        let Ok(Ok(room)) = room else {
            return Err(failed("begin", "no connection is free"));
        };
        let tx = Tx {
            client: self.client().await?,
            pool: self.clone(),
            _room: room,
        };
        tx.batch("begin", begin).await?;
        Ok(tx)
    }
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

impl Tx {
    /// `what` names the step in an error.
    pub async fn rows(
        &self,
        what: &str,
        sql: &'static str,
        params: &[Param<'_>],
    ) -> Result<Vec<Row>, StoreError> {
        answer(what, self.client.query(sql, params)).await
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
        answer(what, self.client.execute(sql, params)).await
    }

    /// Several statements, without parameters.
    pub async fn batch(&self, what: &str, sql: &'static str) -> Result<(), StoreError> {
        answer(what, self.client.batch_execute(sql)).await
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
        match timeout_at(end, self.client.batch_execute("COMMIT")).await {
            Ok(Ok(())) => {
                self.give_back();
                Ok(())
            }
            Ok(Err(error)) => {
                let severity = error
                    .as_db_error()
                    .and_then(|error| error.parsed_severity());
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

    /// Only a connection whose transaction has ended goes back.
    fn give_back(self) {
        self.pool.idle().push(self.client);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
