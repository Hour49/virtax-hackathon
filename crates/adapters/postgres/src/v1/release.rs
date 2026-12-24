//! The gate, the live release and the switch.

use super::access;
use super::pool::{Pool, Tx, damaged, get, number};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use yours_core::ids::{OperationId, PersonId, ReleaseId};
use yours_core::ports::live::{Gate, LiveRelease, StoreError, Switch, SwitchError};
use yours_core::serves::AppVersion;

/// Everything that needs the gate to stay as it is takes this lock shared, and reads the row in its
/// next statement. A lock on the row itself would not do: busy savers keep a pause out of it.
const HOLD: &str = "SELECT pg_advisory_xact_lock_shared(1)";
/// Waits for everyone who holds it, and lets nobody in who comes later.
const HOLD_ALONE: &str = "SELECT pg_advisory_xact_lock(1)";

/// The gate, which stays like this until the transaction ends.
pub async fn hold_gate(tx: &Tx) -> Result<Gate, StoreError> {
    tx.run("hold the gate", HOLD, &[]).await?;
    let row = tx.row("gate", "SELECT open FROM gate", &[]).await?;
    let row = row.ok_or_else(|| damaged("the gate has no row"))?;
    Ok(if get(&row, "open")? {
        Gate::Open
    } else {
        Gate::Closed
    })
}

/// Waits for running saves, access changes and switches.
pub async fn hold_gate_alone(tx: &Tx) -> Result<(), StoreError> {
    tx.run("wait for running saves", HOLD_ALONE, &[]).await?;
    Ok(())
}

/// A transaction in which no statement runs past `end`. The server has to give up too: a pause that
/// waits there without us would keep every new save out.
pub async fn begin_until(pool: &Arc<Pool>, end: Instant) -> Result<Tx, StoreError> {
    let tx = pool.write().await?;
    let left = end.saturating_duration_since(Instant::now()).as_millis();
    // 0 would mean "no limit".
    let left = left.max(1).to_string();
    let sql = "SELECT set_config('statement_timeout', $1, true)";
    tx.run("limit the time", sql, &[&left]).await?;
    Ok(tx)
}

/// It takes at most this long in all. Then the gate stays open. If the commit is already on its way,
/// the answer is `Unknown`: `hold_gate` waits for that commit, so asking then tells the truth.
pub async fn close_gate(pool: &Arc<Pool>, limit: Duration) -> Result<(), StoreError> {
    let end = Instant::now() + limit;
    let closing = timeout_at(end, async {
        let tx = begin_until(pool, end).await?;
        match set_gate(&tx, Gate::Closed).await {
            Ok(()) => Ok(tx),
            Err(error) => {
                tx.undo().await;
                Err(error)
            }
        }
    });
    match closing.await {
        Ok(tx) => tx?.commit_until(end).await,
        Err(_) => Err(StoreError::Failed {
            why: "close the gate: saves are still running".to_owned(),
        }),
    }
}

pub async fn set_gate(tx: &Tx, gate: Gate) -> Result<(), StoreError> {
    hold_gate_alone(tx).await?;
    let open = gate == Gate::Open;
    match tx
        .run("gate", "UPDATE gate SET open = $1", &[&open])
        .await?
    {
        1 => Ok(()),
        _ => Err(damaged("the gate has no row")),
    }
}

/// Without a lock. Inside a save the open gate keeps the switch away, and a read sees one moment.
pub async fn live_release(tx: &Tx) -> Result<ReleaseId, StoreError> {
    let live = read_live(tx, "SELECT release, last_switch FROM release").await?;
    Ok(live.release)
}

/// Takes the lock of the switch, so it waits for one that is still being saved. If that one's
/// client is gone before its commit, the server ends it, and the old release is final.
pub async fn lock_live(tx: &Tx) -> Result<LiveRelease, StoreError> {
    read_live(tx, "SELECT release, last_switch FROM release FOR UPDATE").await
}

async fn read_live(tx: &Tx, sql: &'static str) -> Result<LiveRelease, StoreError> {
    let row = tx.row("live release", sql, &[]).await?;
    let row = row.ok_or_else(|| damaged("the live release has no row"))?;
    let last_switch: Option<String> = get(&row, "last_switch")?;
    let last_switch = last_switch.map(OperationId::new).transpose();
    Ok(LiveRelease {
        release: ReleaseId::new(get::<String>(&row, "release")?).map_err(damaged)?,
        last_switch: last_switch.map_err(damaged)?,
    })
}

pub async fn switch(tx: &Tx, switch: &Switch) -> Result<(), SwitchError> {
    let gate = hold_gate(tx).await?;
    if lock_live(tx).await?.release != switch.from {
        return Err(SwitchError::OtherRelease);
    }
    if gate == Gate::Open {
        return Err(SwitchError::GateOpen);
    }
    let people = access::lock_everyone(tx).await?;
    let plan: BTreeMap<&PersonId, &AppVersion> =
        switch.people.iter().map(|(id, to)| (id, to)).collect();
    // Both are in the order of the IDs.
    let everyone = people.iter().map(|(id, _)| id);
    if plan.len() != switch.people.len() || !plan.keys().copied().eq(everyone) {
        return Err(SwitchError::PeopleMissing);
    }

    let (mut names, mut versions, mut epochs) = (Vec::new(), Vec::new(), Vec::new());
    for ((person, access), version) in people.iter().zip(plan.into_values()) {
        let moved = access.move_to(version.clone()).map_err(damaged)?;
        names.push(person.as_str());
        versions.push(version.to_string());
        epochs.push(number(moved.epoch().into())?);
    }
    tx.run(
        "move everyone",
        "UPDATE access SET version = new.version, epoch = new.epoch, last_epoch = new.epoch,
             trial_version = NULL, trial_epoch = NULL, trial_until = NULL,
             trial_copies_from = NULL, trial_copies_to = NULL
         FROM unnest($1::text[], $2::text[], $3::bigint[]) AS new (person, version, epoch)
         WHERE access.person = new.person",
        &[&names, &versions, &epochs],
    )
    .await?;
    tx.run("end all trials", "DELETE FROM trial_extras", &[])
        .await?;
    tx.run(
        "switch",
        "UPDATE release SET release = $1, last_switch = $2",
        &[&switch.to.as_str(), &switch.operation.as_str()],
    )
    .await?;
    Ok(())
}
