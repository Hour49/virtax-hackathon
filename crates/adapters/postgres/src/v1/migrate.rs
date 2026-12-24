//! Database changes of a release. Their SQL is part of this program, and a release names it by its
//! hash, so nobody can hand in SQL of their own.

use super::pool::{Pool, Tx};
use super::release::hold_gate_alone;
use std::sync::Arc;
use yours_core::formats::release::Migration;
use yours_core::ids::Hash;
use yours_core::ports::live::StoreError;

/// The first release makes the tables.
pub const SCHEMA: &str = include_str!("schema.sql");
const KNOWN: [&str; 2] = [SCHEMA, crate::v2::CHANGE];

fn sql_of(migration: &Migration) -> Result<&'static str, StoreError> {
    let known = KNOWN.into_iter();
    let mut known = known.filter(|sql| Hash::of(sql.as_bytes()) == migration.sha256);
    known.next().ok_or_else(|| StoreError::Refused {
        why: format!("migration {}: we have no SQL with this hash", migration.id),
    })
}

/// One transaction for each, in order.
pub async fn migrate(pool: &Arc<Pool>, migrations: &[Migration]) -> Result<(), StoreError> {
    let with_sql = migrations.iter().map(|one| Ok((one, sql_of(one)?)));
    let with_sql: Vec<_> = with_sql.collect::<Result<_, StoreError>>()?;
    for (migration, sql) in with_sql {
        let tx = pool.write().await?;
        let result = change(&tx, migration.id.as_str(), sql).await;
        tx.finish(result).await?;
    }
    Ok(())
}

/// `sql` is one of `KNOWN`. The caller ends the transaction.
pub async fn change(tx: &Tx, id: &str, sql: &'static str) -> Result<(), StoreError> {
    hold_gate_alone(tx).await?;
    let table = "CREATE TABLE IF NOT EXISTS migrations (id text PRIMARY KEY, sha256 text NOT NULL)";
    tx.batch("table of migrations", table).await?;
    // An ID that ran before is an error, and the primary key says so.
    tx.run_change(
        "record the migration",
        "INSERT INTO migrations (id, sha256) VALUES ($1, $2)",
        &[&id, &Hash::of(sql.as_bytes()).as_str()],
    )
    .await?;
    tx.batch_change("migration", sql).await
}
