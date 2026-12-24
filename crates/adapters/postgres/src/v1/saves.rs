//! One save, one transaction. The order of the steps is in spec 02.

use super::pool::{Tx, get, number};
use super::release::{hold_gate, live_release};
use super::repeats::{Claimed, Name};
use super::{access, extras, rights};
use serde_json::{Value, json};
use yours_core::access::{Arrived, Refusal};
use yours_core::formats::class_app_v1::{NewAssignment, NewMessage, NewSubmission, Write};
use yours_core::ids::{Epoch, PersonId, RowId, SaveStep};
use yours_core::ports::live::{DataError, Gate, Saved, StoreError};
use yours_core::time::{TextTime, Time};

const AGAINST_THE_RULES: DataError = DataError::Refused(Refusal::AppRule);

pub async fn save(
    tx: &Tx,
    from: &Arrived,
    step: SaveStep,
    write: &Write,
    now: Time,
) -> Result<Saved, DataError> {
    if hold_gate(tx).await? == Gate::Closed {
        return Err(DataError::GateClosed);
    }
    let person = from.person();
    let access = access::keep(tx, person).await?;
    let access = access.ok_or(DataError::Refused(Refusal::NotCurrent))?;
    let live = live_release(tx).await?;
    let admitted = from
        .admit(&access, &live, now)
        .map_err(DataError::Refused)?;
    admitted.may_write(write).map_err(DataError::Refused)?;
    rights::check(tx, person, write).await?;

    let save = from.save(step, write.clone());
    let name = Name::of(&save)?;
    if let Claimed::Before(answer) = name.claim(tx).await? {
        return Ok(Saved::Before(answer));
    }

    // From here on, the rules that this save itself can change.
    let trial = access.stored_trial().filter(|_| admitted.is_trial());
    let trial = trial.map(|trial| trial.epoch);
    let (status, answer) = change(tx, person, write, trial, now).await?;
    name.store(tx, status, &answer, now).await?;
    Ok(Saved::Now(answer))
}

/// The change with its status and answer.
async fn change(
    tx: &Tx,
    person: &PersonId,
    write: &Write,
    trial: Option<Epoch>,
    now: Time,
) -> Result<(i32, Value), DataError> {
    if holds_nul(write) {
        return Err(AGAINST_THE_RULES);
    }
    match write {
        Write::CreateAssignment(new) => Ok((201, create_assignment(tx, person, new, now).await?)),
        Write::CreateSubmission(new) => Ok((201, create_submission(tx, person, new, now).await?)),
        Write::CreateMessage(new) => Ok((201, create_message(tx, person, new, now).await?)),
        Write::PutExtra(extra, value) => {
            let value = value.as_json();
            if !extras::put(tx, person, extra, value, trial).await? {
                return Err(AGAINST_THE_RULES);
            }
            Ok((200, json!({ "value": value })))
        }
        Write::DeleteExtra(extra) => {
            extras::delete(tx, person, extra, trial).await?;
            Ok((204, Value::Null))
        }
    }
}

/// Postgres cannot store the character U+0000, neither in text nor in JSON. We refuse it, because
/// sending it again would never help.
fn holds_nul(write: &Write) -> bool {
    match write {
        Write::CreateAssignment(new) => {
            new.title.as_str().contains('\0') || new.instructions.as_str().contains('\0')
        }
        Write::CreateSubmission(new) => new.work.as_str().contains('\0'),
        Write::CreateMessage(new) => new.text.as_str().contains('\0'),
        Write::PutExtra(_, value) => json_holds_nul(value.as_json()),
        Write::DeleteExtra(_) => false,
    }
}

fn json_holds_nul(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains('\0'),
        Value::Array(items) => items.iter().any(json_holds_nul),
        Value::Object(fields) => fields
            .iter()
            .any(|(name, value)| name.contains('\0') || json_holds_nul(value)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

pub fn row_id(row: &tokio_postgres::Row, column: &str) -> Result<RowId, StoreError> {
    u64::try_from(get::<i64>(row, column)?)
        .ok()
        .and_then(|id| RowId::try_from(id).ok())
        .ok_or_else(|| super::pool::damaged("a row number is out of range"))
}

async fn create_assignment(
    tx: &Tx,
    person: &PersonId,
    new: &NewAssignment,
    now: Time,
) -> Result<Value, DataError> {
    if new.deadline.0 <= now {
        return Err(AGAINST_THE_RULES);
    }
    let row = tx
        .row(
            "create assignment",
            "INSERT INTO assignments (class, title, instructions, deadline, created_by, created_at)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
            &[
                &new.class.as_str(),
                &new.title.as_str(),
                &new.instructions.as_str(),
                &String::from(new.deadline),
                &person.as_str(),
                &String::from(TextTime(now)),
            ],
        )
        .await?;
    Ok(json!({
        "id": new_id(row)?,
        "class": new.class,
        "title": new.title,
        "instructions": new.instructions,
        "deadline": new.deadline,
        "created_by": person,
        "created_at": TextTime(now),
    }))
}

async fn create_submission(
    tx: &Tx,
    person: &PersonId,
    new: &NewSubmission,
    now: Time,
) -> Result<Value, DataError> {
    // One for each assignment and pupil. The database decides, also between two saves at once.
    let row = tx
        .row(
            "create submission",
            "INSERT INTO submissions (assignment, pupil, work, submitted_at)
             VALUES ($1, $2, $3, $4) ON CONFLICT (assignment, pupil) DO NOTHING RETURNING id",
            &[
                &number(new.assignment.into())?,
                &person.as_str(),
                &new.work.as_str(),
                &String::from(TextTime(now)),
            ],
        )
        .await?;
    if row.is_none() {
        return Err(AGAINST_THE_RULES);
    }
    Ok(json!({
        "id": new_id(row)?,
        "assignment": new.assignment,
        "pupil": person,
        "work": new.work,
        "submitted_at": TextTime(now),
    }))
}

async fn create_message(
    tx: &Tx,
    person: &PersonId,
    new: &NewMessage,
    now: Time,
) -> Result<Value, DataError> {
    let row = tx
        .row(
            "create message",
            r#"INSERT INTO messages ("from", "to", about_pupil, text, sent_at)
             VALUES ($1, $2, $3, $4, $5) RETURNING id"#,
            &[
                &person.as_str(),
                &new.to.as_str(),
                &new.about_pupil.as_str(),
                &new.text.as_str(),
                &String::from(TextTime(now)),
            ],
        )
        .await?;
    Ok(json!({
        "id": new_id(row)?,
        "from": person,
        "to": new.to,
        "about_pupil": new.about_pupil,
        "text": new.text,
        "sent_at": TextTime(now),
    }))
}

fn new_id(row: Option<tokio_postgres::Row>) -> Result<RowId, StoreError> {
    let row = row.ok_or_else(|| super::pool::damaged("a new row has no number"))?;
    row_id(&row, "id")
}
