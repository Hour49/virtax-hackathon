//! Fills an empty database with the tables of a release and an invented school: `contracts/seed.json`, or the
//! one of the demo.
//! The school of release 2 is the one of release 1 with the change that an update makes, so that a wish is
//! tested on the same data as people have after it.

use super::migrate::{SCHEMA, change};
use super::pool::{Pool, Tx, damaged, failed, get};
use super::worlds::{Login, Tunnels};
use crate::v2;
use postgres_protocol::password::scram_sha_256;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use yours_core::ids::{MachineId, ReleaseId};
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;

/// The first release. The schema writes the same name into its row.
pub const RELEASE: &str = "release-1";
const SECOND: &str = "release-2";
const IS_SECOND: &str = "UPDATE release SET release = 'release-2'";

/// What a new database begins with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seed {
    /// `contracts/seed.json`. Every test world has it.
    Test,
    /// `contracts/demo-school.json`, only for the live database of a demo.
    Demo,
}

impl Seed {
    const fn text(self) -> &'static str {
        match self {
            Self::Test => include_str!("../../../../../contracts/seed.json"),
            Self::Demo => include_str!("../../../../../contracts/demo-school.json"),
        }
    }
}

/// Any table, view, index or sequence, also of somebody else. A list of our own names would miss the
/// tables of the next release.
const HAS_SOMETHING: &str = "SELECT EXISTS (
    SELECT FROM pg_class JOIN pg_namespace ON pg_namespace.oid = relnamespace
    WHERE nspname !~ '^pg_' AND nspname <> 'information_schema') AS something";

macro_rules! from_seed {
    ($($table:literal)*) => {
        [$(concat!(
            "INSERT INTO ", $table, " SELECT * FROM jsonb_populate_recordset(NULL::", $table,
            ", $1::jsonb -> '", $table, "')"
        )),*]
    };
}
/// The seed has these tables under the same name, with the same columns.
const TABLES: [&str; 7] =
    from_seed!("people" "classes" "parents" "assignments" "submissions" "messages" "extras");

macro_rules! next_numbers {
    ($($table:literal)*) => {
        concat!($(
            "SELECT setval(pg_get_serial_sequence('", $table, "', 'id'), (SELECT max(id) FROM ",
            $table, "));"
        ),*)
    };
}
/// The seed brings their numbers, so the next number has to be told.
const NUMBERED: &str = next_numbers!("assignments" "submissions" "messages");
const EVERYONE: &str = "INSERT INTO access (person, version, epoch, last_epoch)
    SELECT id, 'main', 1, 1 FROM people";

/// `ALTER ROLE` takes no parameters. The server keeps what is a hash already as it is.
const SET_PASSWORD: &str = "DO $$ BEGIN
    EXECUTE format('ALTER ROLE CURRENT_USER PASSWORD %L', current_setting('yours.password'));
    END $$";

/// The database at this address, whose password stays the same.
pub async fn fill(url: &Secret<String>) -> Result<(), StoreError> {
    let pool = Arc::new(Pool::new(url)?);
    let filled = async {
        let tx = pool.write().await?;
        let filled = fill_school(&tx, Tables::First, Seed::Test).await;
        tx.finish(filled).await
    };
    let filled = filled.await;
    pool.close().await;
    filled
}

/// The database in a new machine. It still has the starting password of its image, which anybody can
/// know, and gets ours together with the school: both or nothing. It waits at most this long until
/// the database answers. No connection of ours is left in the end.
pub async fn fill_machine(
    tunnels: Arc<dyn Tunnels>,
    machine: &MachineId,
    release: &ReleaseId,
    seed: Seed,
    starting: &Secret<String>,
    limit: Duration,
) -> Result<(), StoreError> {
    let tables = Tables::of(release)?;
    let fill = async |tx: &Tx| fill_school(tx, tables, seed).await;
    in_machine(tunnels, machine, starting, limit, fill).await
}

/// All of `fill_machine` but what comes into the database.
pub(crate) async fn in_machine(
    tunnels: Arc<dyn Tunnels>,
    machine: &MachineId,
    starting: &Secret<String>,
    limit: Duration,
    fill: impl AsyncFnOnce(&Tx) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let ours = tunnels.login(machine)?;
    let start = Login {
        password: starting.clone(),
        ..ours
    };
    let pool = Arc::new(Pool::in_machine(tunnels, machine, &start));
    let filled = async {
        pool.answers(limit).await?;
        let tx = pool.write().await?;
        let steps = async {
            fill(&tx).await?;
            set_password(&tx, &ours.password).await
        };
        let filled = steps.await;
        tx.finish(filled).await
    };
    let filled = filled.await;
    pool.close().await;
    filled
}

/// The releases whose tables we have.
#[derive(Clone, Copy)]
enum Tables {
    First,
    Second,
}

impl Tables {
    fn of(release: &ReleaseId) -> Result<Self, StoreError> {
        match release.as_str() {
            RELEASE => Ok(Self::First),
            SECOND => Ok(Self::Second),
            _ => {
                let why = format!("we have no tables of {release}");
                Err(failed("the school", &why))
            }
        }
    }
}

/// In one transaction, which the caller ends.
async fn fill_school(tx: &Tx, tables: Tables, seed: Seed) -> Result<(), StoreError> {
    school(tx, seed).await?;
    if let Tables::Second = tables {
        change(tx, v2::CHANGE_ID, v2::CHANGE).await?;
        tx.batch("the release", IS_SECOND).await?;
    }
    Ok(())
}

pub(crate) async fn must_be_empty(tx: &Tx) -> Result<(), StoreError> {
    let row = tx.row("look for tables", HAS_SOMETHING, &[]).await?;
    let row = row.ok_or_else(|| failed("look for tables", "no answer"))?;
    if get(&row, "something")? {
        let why = "the database is not empty. Nothing was changed";
        return Err(failed("the school", why));
    }
    Ok(())
}

async fn school(tx: &Tx, seed: Seed) -> Result<(), StoreError> {
    let seed: Value = serde_json::from_str(seed.text()).map_err(damaged)?;
    must_be_empty(tx).await?;
    tx.batch("the tables", SCHEMA).await?;
    for table in TABLES {
        tx.run("the school", table, &[&seed]).await?;
    }
    tx.batch("the next numbers", NUMBERED).await?;
    tx.batch("everyone's access", EVERYONE).await
}

/// The server never sees the password itself, so it can't get into the server's log either.
async fn set_password(tx: &Tx, password: &Secret<String>) -> Result<(), StoreError> {
    let hash = scram_sha_256(password.expose().as_bytes());
    let keep = "SELECT set_config('yours.password', $1, true)";
    tx.run("the password", keep, &[&hash]).await?;
    tx.batch("the password", SET_PASSWORD).await
}
