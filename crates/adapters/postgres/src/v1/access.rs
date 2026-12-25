//! Who uses which version: the person's row, and what a trial's end does to its small records.

use super::extras;
use super::pool::{Tx, damaged, get, number};
use super::release::hold_gate;
use tokio_postgres::Row;
use yours_core::access::{CopyRecords, PersonAccess, Trial};
use yours_core::ids::{Epoch, FamilyId, PersonId, VersionId};
use yours_core::ports::live::{AccessChange, ChangeError, Gate, StoreError};
use yours_core::serves::AppVersion;
use yours_core::time::Time;

macro_rules! select {
    ($rest:literal) => {
        concat!(
            "SELECT person, version, epoch, last_epoch, trial_version, trial_epoch, trial_until,
                 trial_copies_from, trial_copies_to
             FROM access ",
            $rest
        )
    };
}

fn epoch(value: i64) -> Result<Epoch, StoreError> {
    u64::try_from(value)
        .map_err(damaged)
        .and_then(|value| Epoch::new(value).map_err(damaged))
}

fn trial(row: &Row) -> Result<Option<Trial>, StoreError> {
    let version: Option<String> = get(row, "trial_version")?;
    let number: Option<i64> = get(row, "trial_epoch")?;
    let until: Option<i64> = get(row, "trial_until")?;
    match (version, number, until, copies(row)?) {
        (None, None, None, None) => Ok(None),
        (Some(version), Some(number), Some(until), copies) => Ok(Some(Trial {
            version: VersionId::new(version).map_err(damaged)?,
            epoch: epoch(number)?,
            until: u64::try_from(until)
                .map_err(damaged)
                .and_then(|until| Time::from_seconds(until).map_err(damaged))?,
            copies,
        })),
        _ => Err(damaged("a trial with a part missing")),
    }
}

fn copies(row: &Row) -> Result<Option<CopyRecords>, StoreError> {
    let from: Option<String> = get(row, "trial_copies_from")?;
    let to: Option<String> = get(row, "trial_copies_to")?;
    match (from, to) {
        (None, None) => Ok(None),
        (Some(from), Some(to)) => Ok(Some(CopyRecords {
            from: FamilyId::new(from).map_err(damaged)?,
            to: FamilyId::new(to).map_err(damaged)?,
        })),
        _ => Err(damaged("a trial that copies records with a part missing")),
    }
}

fn person_access(row: &Row) -> Result<PersonAccess, StoreError> {
    PersonAccess::from_row(
        AppVersion::try_from(get::<String>(row, "version")?).map_err(damaged)?,
        epoch(get(row, "epoch")?)?,
        trial(row)?,
        epoch(get(row, "last_epoch")?)?,
    )
    .map_err(damaged)
}

async fn find(
    tx: &Tx,
    sql: &'static str,
    person: &PersonId,
) -> Result<Option<PersonAccess>, StoreError> {
    let row = tx.row("access row", sql, &[&person.as_str()]).await?;
    row.as_ref().map(person_access).transpose()
}

/// Without a lock, for reads.
pub async fn look(tx: &Tx, person: &PersonId) -> Result<Option<PersonAccess>, StoreError> {
    find(tx, select!("WHERE person = $1"), person).await
}

/// For a save: the row stays as it is until the save has ended. A plain read would let in a save
/// whose right ends at the same moment.
pub async fn keep(tx: &Tx, person: &PersonId) -> Result<Option<PersonAccess>, StoreError> {
    find(tx, select!("WHERE person = $1 FOR SHARE"), person).await
}

async fn all(tx: &Tx, sql: &'static str) -> Result<Vec<(PersonId, PersonAccess)>, StoreError> {
    let rows = tx.rows("access rows", sql, &[]).await?;
    rows.iter()
        .map(|row| {
            let person = PersonId::new(get::<String>(row, "person")?).map_err(damaged)?;
            Ok((person, person_access(row)?))
        })
        .collect()
}

/// In the order of their IDs.
pub async fn everyone(tx: &Tx) -> Result<Vec<(PersonId, PersonAccess)>, StoreError> {
    all(tx, select!(r#"ORDER BY person COLLATE "C""#)).await
}

/// In the order of their IDs.
pub async fn lock_everyone(tx: &Tx) -> Result<Vec<(PersonId, PersonAccess)>, StoreError> {
    all(tx, select!(r#"ORDER BY person COLLATE "C" FOR UPDATE"#)).await
}

pub async fn change(
    tx: &Tx,
    person: &PersonId,
    change: &AccessChange,
    now: Time,
) -> Result<PersonAccess, ChangeError> {
    if hold_gate(tx).await? == Gate::Closed {
        return Err(ChangeError::GateClosed);
    }
    // Waits for this person's running saves, so none of them can add a record meanwhile.
    let access = find(tx, select!("WHERE person = $1 FOR UPDATE"), person)
        .await?
        .ok_or(ChangeError::NoSuchPerson)?;
    let access = match change {
        AccessChange::StartTrial {
            version,
            until,
            copies,
        } => access.start_trial(version.clone(), copies.clone(), *until, now)?,
        AccessChange::Accept { epoch } => {
            let accepted = access.accept_trial(*epoch, now)?;
            if let Some(copy) = access
                .stored_trial()
                .and_then(|trial| trial.copies.as_ref())
            {
                extras::copy(tx, person, copy).await?;
            }
            extras::accept_trial(tx, person, *epoch).await?;
            if extras::are_too_many(tx, person).await? {
                return Err(ChangeError::TooManyRecords);
            }
            accepted
        }
        AccessChange::EndTrial { epoch } => access.end_trial(*epoch)?,
        AccessChange::MoveTo(version) => access.move_to(version.clone())?,
    };
    extras::forget_trials(tx, person).await?;
    store(tx, person, &access).await?;
    Ok(access)
}

async fn store(tx: &Tx, person: &PersonId, access: &PersonAccess) -> Result<(), StoreError> {
    let trial = access.stored_trial();
    let trial_epoch = trial.map(|trial| number(trial.epoch.into())).transpose()?;
    let trial_until = trial
        .map(|trial| number(trial.until.seconds()))
        .transpose()?;
    let copies = trial.and_then(|trial| trial.copies.as_ref());
    tx.run(
        "change access",
        "UPDATE access SET version = $2, epoch = $3, last_epoch = $4,
             trial_version = $5, trial_epoch = $6, trial_until = $7,
             trial_copies_from = $8, trial_copies_to = $9
         WHERE person = $1",
        &[
            &person.as_str(),
            &access.version().to_string(),
            &number(access.epoch().into())?,
            &number(access.last_epoch().into())?,
            &trial.map(|trial| trial.version.as_str()),
            &trial_epoch,
            &trial_until,
            &copies.map(|copies| copies.from.as_str()),
            &copies.map(|copies| copies.to.as_str()),
        ],
    )
    .await?;
    Ok(())
}
