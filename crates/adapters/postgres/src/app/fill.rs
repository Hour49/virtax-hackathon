//! Fills an empty database with our own tables, and with the tables and rows of an app package.

use super::AppSql;
use crate::v1::migrate::SCHEMA;
use crate::v1::pool::{Pool, Tx, damaged, failed};
use crate::v1::school::must_be_empty;
use serde_json::Value;
use std::sync::Arc;
use yours_core::app::{Contract, Data, PEOPLE};
use yours_core::ids::ReleaseId;
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;

/// Where our own tables begin in the schema of the class app. They are the same for every app.
const OURS: &str = "-- What is live, and may people save?";
const EVERYONE: &str = "INSERT INTO access (person, version, epoch, last_epoch)
    SELECT id, 'main', 1, 1 FROM jsonb_to_recordset($1::jsonb) AS people (id text)";

/// What a new database of a package begins with.
#[derive(Clone)]
pub struct AppSeed {
    pub contract: Arc<Contract>,
    pub data: Arc<Data>,
}

/// The database at this address, whose password stays the same.
pub async fn fill(
    url: &Secret<String>,
    seed: &AppSeed,
    release: &ReleaseId,
) -> Result<(), StoreError> {
    let pool = Arc::new(Pool::new(url)?);
    let filled = async {
        let tx = pool.write().await?;
        let result = tables_and_rows(&tx, seed, release).await;
        tx.finish(result).await
    };
    let filled = filled.await;
    pool.close().await;
    filled
}

/// In one transaction, which the caller ends.
pub(crate) async fn tables_and_rows(
    tx: &Tx,
    seed: &AppSeed,
    release: &ReleaseId,
) -> Result<(), StoreError> {
    must_be_empty(tx).await?;
    let ours = SCHEMA.find(OURS).and_then(|from| SCHEMA.get(from..));
    let ours = ours.ok_or_else(|| failed("our tables", "the schema has another form"))?;
    tx.batch("our tables", ours).await?;
    let app = AppSql::new(seed.contract.clone());
    tx.batch("the tables of the app", app.empty_tables())
        .await?;
    for table in seed.contract.tables.keys() {
        let rows = seed.data.rows(table.as_str());
        let rows = serde_json::to_value(rows).map_err(damaged)?;
        tx.run("the rows of the app", app.table(table)?.fill, &[&rows])
            .await?;
    }
    tx.batch("the rules of the tables", app.after_the_rows())
        .await?;
    let people: Value = serde_json::to_value(seed.data.rows(PEOPLE)).map_err(damaged)?;
    tx.run("everyone's access", EVERYONE, &[&people]).await?;
    let sql = "UPDATE release SET release = $1";
    tx.run("the release", sql, &[&release.as_str()]).await?;
    Ok(())
}
