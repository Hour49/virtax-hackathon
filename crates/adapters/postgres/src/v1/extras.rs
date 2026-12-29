//! Small records of wishes. A trial keeps its own, apart from the accepted ones, until the "yes".
//!
//! `trial` is the one that asks. `None` is the current version. A trial of a shared version looks through to
//! the records of the person's old wish: they count there as records of the new one, and a yes copies them.

use super::pool::{Tx, damaged, get, number};
use serde_json::Value;
use yours_core::access::Trial;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::ids::{Epoch, ExtraKey, FamilyId, PersonId};
use yours_core::ports::live::{CopyRecords, StoreError};

/// The most small records of one wish and person.
const MOST: i64 = 1000;

fn trial_number(trial: Option<&Trial>) -> Result<Option<i64>, StoreError> {
    trial.map(|trial| number(trial.epoch.into())).transpose()
}

/// The family whose records count in this trial as records of `family`, too.
fn old_family<'a>(trial: Option<&'a Trial>, family: &FamilyId) -> Option<&'a str> {
    let copies = trial?.copies.as_ref();
    let copies = copies.filter(|copies| copies.to == *family)?;
    Some(copies.from.as_str())
}

/// What this person's app sees: what the trial saved, then the record of the old wish, then the accepted one.
/// An empty value in `trial_extras` is a deletion.
pub async fn find(
    tx: &Tx,
    person: &PersonId,
    extra: &ExtraRef,
    trial: Option<&Trial>,
) -> Result<Option<Value>, StoreError> {
    let row = tx
        .row(
            "small record",
            "SELECT value FROM (
                 SELECT value, 1 AS place FROM trial_extras
                 WHERE family = $1 AND person = $2 AND key = $3 AND epoch = $4
                 UNION ALL
                 SELECT value, 2 FROM extras WHERE family = $5 AND person = $2 AND key = $3
                 UNION ALL
                 SELECT value, 3 FROM extras WHERE family = $1 AND person = $2 AND key = $3
             ) AS found ORDER BY place LIMIT 1",
            &[
                &extra.family.as_str(),
                &person.as_str(),
                &extra.key.as_str(),
                &trial_number(trial)?,
                &old_family(trial, &extra.family),
            ],
        )
        .await?;
    match row {
        Some(row) => get(&row, "value"),
        None => Ok(None),
    }
}

/// Of the accepted ones. Sorted here, because the order of the database depends on its language.
pub async fn keys(
    tx: &Tx,
    person: &PersonId,
    family: &FamilyId,
) -> Result<Vec<ExtraKey>, StoreError> {
    let rows = tx
        .rows(
            "keys of small records",
            "SELECT key FROM extras WHERE family = $1 AND person = $2",
            &[&family.as_str(), &person.as_str()],
        )
        .await?;
    let mut keys = Vec::new();
    for row in &rows {
        let key = ExtraKey::new(get::<&str>(row, "key")?);
        keys.push(key.map_err(|_| damaged("the key of a small record"))?);
    }
    keys.sort();
    Ok(keys)
}

/// One change at a time to the records of a person and a wish. Whoever counts them needs it, and
/// so does everyone who changes how many there are. It is the last lock that a save takes.
async fn lock(tx: &Tx, person: &PersonId, extra: &ExtraRef) -> Result<(), StoreError> {
    tx.run(
        "wait for other records",
        "SELECT pg_advisory_xact_lock(hashtext($1), hashtext($2))",
        &[&extra.family.as_str(), &person.as_str()],
    )
    .await?;
    Ok(())
}

/// `false`: it would be one record too many, and nothing changed.
pub async fn put(
    tx: &Tx,
    person: &PersonId,
    extra: &ExtraRef,
    value: &Value,
    trial: Option<&Trial>,
) -> Result<bool, StoreError> {
    lock(tx, person, extra).await?;
    // A trial can be over the limit, because the current version goes on saving. Then it may still
    // change what is there.
    let is_new = find(tx, person, extra, trial).await?.is_none();
    if is_new && count(tx, person, extra, trial).await? >= MOST {
        return Ok(false);
    }
    if trial.is_some() {
        put_in_trial(tx, person, extra, Some(value), trial).await?;
    } else {
        tx.run(
            "put record",
            "INSERT INTO extras (family, person, key, value) VALUES ($1, $2, $3, $4)
             ON CONFLICT (family, person, key) DO UPDATE SET value = excluded.value",
            &[
                &extra.family.as_str(),
                &person.as_str(),
                &extra.key.as_str(),
                value,
            ],
        )
        .await?;
    }
    Ok(true)
}

pub async fn delete(
    tx: &Tx,
    person: &PersonId,
    extra: &ExtraRef,
    trial: Option<&Trial>,
) -> Result<(), StoreError> {
    lock(tx, person, extra).await?;
    if trial.is_some() {
        return put_in_trial(tx, person, extra, None, trial).await;
    }
    tx.run(
        "delete record",
        "DELETE FROM extras WHERE family = $1 AND person = $2 AND key = $3",
        &[
            &extra.family.as_str(),
            &person.as_str(),
            &extra.key.as_str(),
        ],
    )
    .await?;
    Ok(())
}

/// `None` as the value: deleted in the trial.
async fn put_in_trial(
    tx: &Tx,
    person: &PersonId,
    extra: &ExtraRef,
    value: Option<&Value>,
    trial: Option<&Trial>,
) -> Result<(), StoreError> {
    tx.run(
        "put record of a trial",
        "INSERT INTO trial_extras (family, person, key, epoch, value)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (family, person, key)
         DO UPDATE SET epoch = excluded.epoch, value = excluded.value",
        &[
            &extra.family.as_str(),
            &person.as_str(),
            &extra.key.as_str(),
            &trial_number(trial)?,
            &value,
        ],
    )
    .await?;
    Ok(())
}

/// In a trial, counted as if the person said yes now.
async fn count(
    tx: &Tx,
    person: &PersonId,
    extra: &ExtraRef,
    trial: Option<&Trial>,
) -> Result<i64, StoreError> {
    let row = tx
        .row(
            "count records",
            "WITH tried AS (
                 SELECT key, value FROM trial_extras
                 WHERE family = $1 AND person = $2 AND epoch = $3
             )
             SELECT (SELECT count(*) FROM tried WHERE value IS NOT NULL)
                  + (SELECT count(DISTINCT key) FROM extras
                     WHERE (family = $1 OR family = $4) AND person = $2
                     AND NOT EXISTS (SELECT 1 FROM tried WHERE tried.key = extras.key)) AS count",
            &[
                &extra.family.as_str(),
                &person.as_str(),
                &trial_number(trial)?,
                &old_family(trial, &extra.family),
            ],
        )
        .await?;
    get(&row.ok_or_else(|| damaged("a count has no row"))?, "count")
}

/// Is any wish of this person over the limit?
pub async fn are_too_many(tx: &Tx, person: &PersonId) -> Result<bool, StoreError> {
    let row = tx
        .row(
            "count all records",
            "SELECT family FROM extras WHERE person = $1
             GROUP BY family HAVING count(*) > $2 LIMIT 1",
            &[&person.as_str(), &MOST],
        )
        .await?;
    Ok(row.is_some())
}

/// What the person used last counts, so a copied record wins over one that was there.
pub async fn copy(tx: &Tx, person: &PersonId, copy: &CopyRecords) -> Result<(), StoreError> {
    tx.run(
        "copy records",
        "INSERT INTO extras (family, person, key, value)
         SELECT $3, person, key, value FROM extras WHERE family = $2 AND person = $1
         ON CONFLICT (family, person, key) DO UPDATE SET value = excluded.value",
        &[&person.as_str(), &copy.from.as_str(), &copy.to.as_str()],
    )
    .await?;
    Ok(())
}

/// What the trial saved and deleted now counts.
pub async fn accept_trial(tx: &Tx, person: &PersonId, trial: Epoch) -> Result<(), StoreError> {
    let trial = number(trial.into())?;
    tx.run(
        "accept deletions",
        "DELETE FROM extras USING trial_extras AS tried
         WHERE tried.person = $1 AND tried.epoch = $2 AND tried.value IS NULL
           AND extras.person = tried.person AND extras.family = tried.family
           AND extras.key = tried.key",
        &[&person.as_str(), &trial],
    )
    .await?;
    tx.run(
        "accept records",
        "INSERT INTO extras (family, person, key, value)
         SELECT family, person, key, value FROM trial_extras
         WHERE person = $1 AND epoch = $2 AND value IS NOT NULL
         ON CONFLICT (family, person, key) DO UPDATE SET value = excluded.value",
        &[&person.as_str(), &trial],
    )
    .await?;
    Ok(())
}

pub async fn forget_trials(tx: &Tx, person: &PersonId) -> Result<(), StoreError> {
    tx.run(
        "forget trials",
        "DELETE FROM trial_extras WHERE person = $1",
        &[&person.as_str()],
    )
    .await?;
    Ok(())
}
