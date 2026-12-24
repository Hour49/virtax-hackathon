//! Sessions and waiting jobs. They belong to the live database.

use super::pool::{Tx, damaged, get, number};
use tokio_postgres::Row;
use yours_core::ids::{Hash, JobId, PersonId};
use yours_core::ports::live::{Job, MOST_SESSIONS, Session, StoreError};
use yours_core::secret::Secret;
use yours_core::time::Time;

/// The database holds only this. A test world is a copy of the database, and a key in it would open
/// a real session. The keys are long and random, so a plain hash is enough.
fn stored(key: &Secret<String>) -> Hash {
    Hash::of(key.expose().as_bytes())
}

/// Ends what is above the limit, up to 100 at a time. One that another sign-in is ending is left to it: so two of
/// them never wait for each other, and for a moment a person can have some more.
pub async fn add_session(tx: &Tx, session: &Session) -> Result<(), StoreError> {
    tx.run(
        "end the oldest sessions",
        "DELETE FROM sessions WHERE key IN (
             SELECT key FROM sessions WHERE key IN (
                 SELECT key FROM sessions WHERE person = $1 ORDER BY until DESC, key OFFSET $2 LIMIT 100
             ) FOR UPDATE SKIP LOCKED)",
        &[&session.person.as_str(), &number(MOST_SESSIONS as u64 - 1)?],
    )
    .await?;
    tx.run(
        "add session",
        "INSERT INTO sessions (key, person, until) VALUES ($1, $2, $3)",
        &[
            &stored(&session.key).as_str(),
            &session.person.as_str(),
            &number(session.until.seconds())?,
        ],
    )
    .await?;
    Ok(())
}

pub async fn session(
    tx: &Tx,
    key: &Secret<String>,
    now: Time,
) -> Result<Option<Session>, StoreError> {
    let sql = "SELECT person, until FROM sessions WHERE key = $1 AND until > $2";
    let now = number(now.seconds())?;
    let row = tx
        .row("session", sql, &[&stored(key).as_str(), &now])
        .await?;
    let Some(row) = row else { return Ok(None) };
    let until = u64::try_from(get::<i64>(&row, "until")?).map_err(damaged)?;
    Ok(Some(Session {
        key: key.clone(),
        person: PersonId::new(get::<String>(&row, "person")?).map_err(damaged)?,
        until: Time::from_seconds(until).map_err(damaged)?,
    }))
}

pub async fn end_session(tx: &Tx, key: &Secret<String>) -> Result<(), StoreError> {
    let sql = "DELETE FROM sessions WHERE key = $1";
    tx.run("end session", sql, &[&stored(key).as_str()]).await?;
    Ok(())
}

pub async fn add_job(tx: &Tx, job: &Job) -> Result<(), StoreError> {
    tx.run(
        "add job",
        "INSERT INTO jobs (id, kind, input) VALUES ($1, $2, $3)",
        &[&job.id.as_str(), &job.kind, &job.input],
    )
    .await?;
    Ok(())
}

pub async fn waiting_jobs(tx: &Tx) -> Result<Vec<Job>, StoreError> {
    let sql = "SELECT id, kind, input FROM jobs WHERE NOT finished ORDER BY sequence";
    let rows = tx.rows("waiting jobs", sql, &[]).await?;
    let job = |row: &Row| {
        Ok(Job {
            id: JobId::new(get::<String>(row, "id")?).map_err(damaged)?,
            kind: get(row, "kind")?,
            input: get(row, "input")?,
        })
    };
    rows.iter().map(job).collect()
}

pub async fn finish_job(tx: &Tx, job: &JobId) -> Result<(), StoreError> {
    let sql = "UPDATE jobs SET finished = true WHERE id = $1";
    tx.run("finish job", sql, &[&job.as_str()]).await?;
    Ok(())
}
