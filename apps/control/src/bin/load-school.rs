//! `load-school` fills an empty database with the tables of release 1 and the invented school of
//! `contracts/seed.json`. `CONTROL_DATABASE_URL` says which. It refuses a database that has anything in
//! it, and changes nothing there.

use control::shell::settings::{SettingsError, database_url};
use serde_json::Value;
use std::process::ExitCode;
use std::time::Duration;
use tokio_postgres::{Client, Config, NoTls};

const SCHEMA: &str = include_str!("../../../../crates/adapters/postgres/src/v1/schema.sql");
const SEED: &str = include_str!("../../../../contracts/seed.json");
/// Tables that the seed has under the same name, with the same columns.
const TABLES: [&str; 7] = [
    "people",
    "classes",
    "parents",
    "assignments",
    "submissions",
    "messages",
    "extras",
];
/// The seed brings their numbers, so the next number has to be told.
const NUMBERED: [&str; 3] = ["assignments", "submissions", "messages"];
/// Any table, view, index or sequence, also of somebody else. A list of our own names would miss the
/// tables of the next release.
const HAS_SOMETHING: &str = "SELECT EXISTS (
    SELECT FROM pg_class JOIN pg_namespace ON pg_namespace.oid = relnamespace
    WHERE nspname !~ '^pg_' AND nspname <> 'information_schema')";

#[derive(Debug, thiserror::Error)]
enum LoadError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error("setting CONTROL_DATABASE_URL: not a value that fits")]
    Address,
    #[error("the database is not empty. Nothing was changed")]
    NotEmpty,
    #[error("contracts/seed.json: {0}")]
    Seed(#[from] serde_json::Error),
    #[error("the database: {}", in_words(.0))]
    Database(#[from] tokio_postgres::Error),
}

/// The library's own text for an error of the server is only "db error".
fn in_words(error: &tokio_postgres::Error) -> String {
    let said = error.as_db_error().map(ToString::to_string);
    said.unwrap_or_else(|| error.to_string())
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => {
            println!("the invented school is in the database");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), LoadError> {
    let url = database_url(&|name| std::env::var_os(name))?;
    // Its error could repeat a part of the address.
    let mut config: Config = url.expose().parse().map_err(|_| LoadError::Address)?;
    config.connect_timeout(Duration::from_secs(15));
    let (client, connection) = config.connect(NoTls).await?;
    // It ends with the client. What goes wrong on it, the client's next call reports.
    tokio::spawn(connection);
    fill(client).await
}

/// One transaction: the whole school or nothing.
async fn fill(mut client: Client) -> Result<(), LoadError> {
    let seed: Value = serde_json::from_str(SEED)?;
    let tx = client.transaction().await?;
    if tx.query_one(HAS_SOMETHING, &[]).await?.try_get(0)? {
        return Err(LoadError::NotEmpty);
    }
    tx.batch_execute(SCHEMA).await?;
    for table in TABLES {
        let sql = format!(
            "INSERT INTO {table} SELECT * FROM jsonb_populate_recordset(NULL::{table}, $1::jsonb -> '{table}')"
        );
        tx.execute(&sql, &[&seed]).await?;
    }
    for table in NUMBERED {
        let sql = format!(
            "SELECT setval(pg_get_serial_sequence('{table}', 'id'), (SELECT max(id) FROM {table}))"
        );
        tx.batch_execute(&sql).await?;
    }
    let everyone = "INSERT INTO access (person, version, epoch, last_epoch)
        SELECT id, 'main', 1, 1 FROM people";
    tx.batch_execute(everyone).await?;
    Ok(tx.commit().await?)
}
