//! One save, one transaction. The order of the steps is in spec 02.

use super::pool::{Param, Tx, get, number};
use super::release::{hold_gate, live_release};
use super::repeats::{Claimed, Name};
use super::{access, extras, rights};
use crate::v2::{Asked, Contract, Data};
use serde_json::{Value, json};
use yours_core::access::{Arrived, Refusal};
use yours_core::formats::class_app_v1::{
    MOST_SENT, MOST_SENT_TEXT, NewAssignment, NewMessage, NewSubmission, SENDER_SECONDS, Write,
};
use yours_core::ids::{Epoch, PersonId, RowId, SaveStep};
use yours_core::ports::live::{DataError, Gate, Saved, StoreError};
use yours_core::time::{TextTime, Time};

const AGAINST_THE_RULES: DataError = DataError::Refused(Refusal::AppRule);

pub async fn save(
    tx: &Tx,
    from: &Arrived,
    step: SaveStep,
    asked: Asked<'_>,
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
    // The open gate keeps the change away until this save has ended.
    let data = Data::of(tx).await?;
    asked.contract().is_served_from(data)?;
    let write = &asked.in_v1();
    admitted.may_write(write).map_err(DataError::Refused)?;
    rights::check(tx, person, write, asked.is_teacher_only()).await?;

    let save = from.save(step, write.clone());
    let name = Name::of(&save, asked)?;
    if let Claimed::Before(answer) = name.claim(tx).await? {
        return Ok(Saved::Before(answer));
    }

    // From here on, the rules that this save itself can change.
    let trial = access.stored_trial().filter(|_| admitted.is_trial());
    let trial = trial.map(|trial| trial.epoch);
    let (status, answer) = change(tx, person, (asked, data), write, trial, now).await?;
    name.store(tx, status, &answer, now).await?;
    name.forget_old(tx, now).await?;
    Ok(Saved::Now(answer))
}

/// The change with its status and answer.
async fn change(
    tx: &Tx,
    person: &PersonId,
    (asked, data): (Asked<'_>, Data),
    write: &Write,
    trial: Option<Epoch>,
    now: Time,
) -> Result<(i32, Value), DataError> {
    if holds_nul(write) {
        return Err(AGAINST_THE_RULES);
    }
    match write {
        Write::CreateAssignment(new) => {
            let answer = create_assignment(tx, person, new, (asked.contract(), data), now);
            Ok((201, answer.await?))
        }
        Write::CreateSubmission(new) => Ok((201, create_submission(tx, person, new, now).await?)),
        Write::CreateMessage(new) => {
            let answer = create_message(tx, person, new, (asked, data), now);
            Ok((201, answer.await?))
        }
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

/// What $1 has saved from $2 to $3: how many, and how much text. In a test world the live data are newer than the clock,
/// and what comes after now doesn't count.
const ASSIGNMENTS_SENT: &str = r#"
    SELECT count(*) AS count, coalesce(sum(octet_length(title) + octet_length(instructions)), 0) AS size
    FROM assignments WHERE created_by = $1 AND created_at COLLATE "C" BETWEEN $2 AND $3"#;
const MESSAGES_SENT: &str = r#"
    SELECT count(*) AS count, coalesce(sum(octet_length(text)), 0) AS size
    FROM messages WHERE "from" = $1 AND sent_at COLLATE "C" BETWEEN $2 AND $3"#;

/// May this person save `size` bytes of text more? `sent` is one of the two questions above. Two saves of one
/// sender come here one after the other: the second one waits, and then its question sees the first one's row.
async fn check_sender(
    tx: &Tx,
    person: &PersonId,
    sent: &'static str,
    size: usize,
    now: Time,
) -> Result<(), DataError> {
    tx.run(
        "wait for the sender's other saves",
        "SELECT pg_advisory_xact_lock(hashtext('sender'), hashtext($1))",
        &[&person.as_str()],
    )
    .await?;
    // Whole seconds, so the oldest that still counts is one second younger than the limit.
    let since = now.seconds().saturating_sub(SENDER_SECONDS - 1);
    let since = Time::from_seconds(since).map_err(super::pool::damaged)?;
    let (since, now) = (String::from(TextTime(since)), String::from(TextTime(now)));
    let params: [Param<'_>; 3] = [&person.as_str(), &since, &now];
    let row = tx.row("what was sent", sent, &params).await?;
    let row = row.ok_or_else(|| super::pool::damaged("a count has no row"))?;
    let (count, before): (i64, i64) = (get(&row, "count")?, get(&row, "size")?);
    let is_full = count >= number(MOST_SENT as u64)?;
    if is_full || before + number(size as u64)? > number(MOST_SENT_TEXT as u64)? {
        return Err(AGAINST_THE_RULES);
    }
    Ok(())
}

/// `$due` is the column of the time by which it is due.
macro_rules! insert_assignment {
    ($due:literal) => {
        concat!(
            "INSERT INTO assignments (class, title, instructions, ",
            $due,
            ", created_by, created_at) VALUES ($1, $2, $3, $4, $5, $6) RETURNING id"
        )
    };
}

async fn create_assignment(
    tx: &Tx,
    person: &PersonId,
    new: &NewAssignment,
    (contract, data): (Contract, Data),
    now: Time,
) -> Result<Value, DataError> {
    if new.deadline.0 <= now {
        return Err(AGAINST_THE_RULES);
    }
    let size = new.title.as_str().len() + new.instructions.as_str().len();
    check_sender(tx, person, ASSIGNMENTS_SENT, size, now).await?;
    let sql = match data {
        Data::Release1 => insert_assignment!("deadline"),
        Data::Release2 => insert_assignment!("due_at"),
    };
    let row = tx
        .row(
            "create assignment",
            sql,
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
        (contract.due()): new.deadline,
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
    (asked, data): (Asked<'_>, Data),
    now: Time,
) -> Result<Value, DataError> {
    check_sender(tx, person, MESSAGES_SENT, new.text.as_str().len(), now).await?;
    let teacher_only = asked.is_teacher_only();
    let sent_at = String::from(TextTime(now));
    let (from, to, about) = (person.as_str(), new.to.as_str(), new.about_pupil.as_str());
    let text = new.text.as_str();
    let old: [Param<'_>; 5] = [&from, &to, &about, &text, &sent_at];
    let changed: [Param<'_>; 6] = [&from, &to, &about, &text, &sent_at, &teacher_only];
    let (sql, params) = match data {
        Data::Release1 => (
            r#"INSERT INTO messages ("from", "to", about_pupil, text, sent_at)
             VALUES ($1, $2, $3, $4, $5) RETURNING id"#,
            &old[..],
        ),
        // A save in contract 1 can't ask for it, and says so to the database.
        Data::Release2 => (
            r#"INSERT INTO messages ("from", "to", about_pupil, text, sent_at, teacher_only)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id"#,
            &changed[..],
        ),
    };
    let row = tx.row("create message", sql, params).await?;
    let saved = json!({
        "id": new_id(row)?,
        "from": person,
        "to": new.to,
        "about_pupil": new.about_pupil,
        "text": new.text,
        "sent_at": TextTime(now),
    });
    Ok(asked.contract().message(saved, teacher_only))
}

fn new_id(row: Option<tokio_postgres::Row>) -> Result<RowId, StoreError> {
    let row = row.ok_or_else(|| super::pool::damaged("a new row has no number"))?;
    row_id(&row, "id")
}
