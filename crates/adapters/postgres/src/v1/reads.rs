//! What a person may read. Each list has its rule in its `WHERE`.

use super::pool::{Param, Tx, get, number};
use super::release::live_release;
use super::rights::{Role, role};
use super::saves::row_id;
use super::{access, extras, me};
use crate::v2::{Contract, Data};
use serde_json::{Value, json};
use tokio_postgres::Row;
use yours_core::access::{Arrived, Refusal};
use yours_core::formats::class_app_v1::{MOST_ITEMS, MOST_LIST_TEXT, Read};
use yours_core::ids::PersonId;
use yours_core::ports::live::{DataError, StoreError};
use yours_core::time::Time;

// A long list of assignments or messages has the newest rows (spec 02, "Long lists"). The innermost query has
// the rights and the filter, the next one adds up the text from the newest row on, and the outer one ends the
// list at the first row that doesn't fit. The last two parameters are the most rows and the most text.

/// `$due` is the column of the time by which it is due.
macro_rules! assignments {
    ($due:literal) => {
        concat!(
            r#"SELECT * FROM (
        SELECT *, sum(octet_length(title) + octet_length(instructions))
            OVER (ORDER BY created_at COLLATE "C" DESC, id DESC) AS size
        FROM (
            SELECT a.id, a.class, a.title, a.instructions, a."#,
            $due,
            r#" AS due, a.created_by, a.created_at
            FROM assignments a JOIN classes c ON c.id = a.class
            WHERE ($1 = ANY (c.teachers) OR c.pupils && $2) AND ($3::text IS NULL OR a.class = $3)
            ORDER BY a.created_at COLLATE "C" DESC, a.id DESC LIMIT $4
        ) AS newest
    ) AS added_up
    WHERE size <= $5 ORDER BY due COLLATE "C", id"#
        )
    };
}
/// $1 are the pupils whose work the person sees, $2 is the person if they teach. $5 is one row more than a list
/// may have, to see that there are too many.
const SUBMISSIONS: &str = r#"
    SELECT s.id, s.assignment, s.pupil, s.work, s.submitted_at
    FROM submissions s
    WHERE (s.pupil = ANY ($1) OR EXISTS (
            SELECT 1 FROM assignments a JOIN classes c ON c.id = a.class
            WHERE a.id = s.assignment AND $2::text = ANY (c.teachers)))
        AND ($3::bigint IS NULL OR s.assignment = $3) AND ($4::text IS NULL OR s.pupil = $4)
    ORDER BY s.assignment, s.pupil COLLATE "C", s.id LIMIT $5"#;
/// `$teacher_only` says of a row whether only the two people themselves may read it. $1 is the person with
/// their children, $3 the person alone.
macro_rules! messages {
    ($teacher_only:literal) => {
        concat!(
            r#"SELECT * FROM (
        SELECT *, sum(octet_length(text)) OVER (ORDER BY sent_at COLLATE "C" DESC, id DESC) AS size
        FROM (
            SELECT id, "from", "to", about_pupil, text, sent_at, "#,
            $teacher_only,
            r#" AS teacher_only
            FROM messages
            WHERE ("from" = ANY ($1) OR "to" = ANY ($1))
                AND (NOT "#,
            $teacher_only,
            r#" OR "from" = $3 OR "to" = $3)
                AND ($2::text IS NULL OR about_pupil = $2)
            ORDER BY sent_at COLLATE "C" DESC, id DESC LIMIT $4
        ) AS newest
    ) AS added_up
    WHERE size <= $5 ORDER BY sent_at COLLATE "C", id"#
        )
    };
}

/// The questions are the same in both contracts.
pub async fn read(
    tx: &Tx,
    from: &Arrived,
    contract: Contract,
    read: &Read,
    now: Time,
) -> Result<Value, DataError> {
    let person = from.person();
    let access = access::look(tx, person).await?;
    let access = access.ok_or(DataError::Refused(Refusal::NotCurrent))?;
    let live = live_release(tx).await?;
    let admitted = from
        .admit(&access, &live, now)
        .map_err(DataError::Refused)?;
    admitted.may_read(read).map_err(DataError::Refused)?;
    let data = Data::of(tx).await?;
    contract.is_served_from(data)?;

    if let Read::Extra(extra) = read {
        let trial = access.stored_trial().filter(|_| admitted.is_trial());
        let trial = trial.map(|trial| trial.epoch);
        return Ok(match extras::find(tx, person, extra, trial).await? {
            Some(value) => json!({ "found": true, "value": value }),
            None => json!({ "found": false }),
        });
    }
    app_data(tx, person, (contract, data), read, now).await
}

async fn app_data(
    tx: &Tx,
    person: &PersonId,
    (contract, data): (Contract, Data),
    read: &Read,
    now: Time,
) -> Result<Value, DataError> {
    let who = person.as_str();
    let sql = "SELECT role FROM people WHERE id = $1";
    let row = tx.row("role", sql, &[&who]).await?;
    let row = row.ok_or(DataError::Refused(Refusal::AppRule))?;
    let role = role(get(&row, "role")?)?;
    let children = children(tx, who).await?;
    let mut family = children.clone();
    family.push(who.to_owned());
    let (most, most_text) = (number(MOST_ITEMS as u64)?, number(MOST_LIST_TEXT as u64)?);

    match read {
        Read::Me => Ok(me::me(tx, who, role, &children, now).await?),
        Read::Assignments { class } => {
            let class = class.as_ref().map(|class| class.as_str());
            let sql = match data {
                Data::Release1 => assignments!("deadline"),
                Data::Release2 => assignments!("due_at"),
            };
            let item = |row: &Row| assignment(row, contract);
            let params: [Param<'_>; 5] = [&who, &family, &class, &most, &most_text];
            list(tx, sql, &params, item).await
        }
        Read::Submissions { assignment, pupil } => {
            let assignment = assignment.map(|id| number(id.into())).transpose()?;
            let pupil = pupil.as_ref().map(|pupil| pupil.as_str());
            let (pupils, teacher) = match role {
                Role::Pupil => (vec![who.to_owned()], None),
                Role::Parent => (children, None),
                Role::Teacher => (Vec::new(), Some(who)),
            };
            let one_more = most + 1;
            let params: [Param<'_>; 5] = [&pupils, &teacher, &assignment, &pupil, &one_more];
            list(tx, SUBMISSIONS, &params, submission).await
        }
        Read::Messages { about_pupil } => {
            let about = about_pupil.as_ref().map(|pupil| pupil.as_str());
            let sql = match data {
                Data::Release1 => messages!("false"),
                Data::Release2 => messages!("teacher_only"),
            };
            let item = |row: &Row| message(row, contract);
            let params: [Param<'_>; 5] = [&family, &about, &who, &most, &most_text];
            list(tx, sql, &params, item).await
        }
        Read::Extra(_) => Err(DataError::Refused(Refusal::OperationNotAllowed)),
    }
}

async fn children(tx: &Tx, who: &str) -> Result<Vec<String>, StoreError> {
    let sql = "SELECT children FROM parents WHERE person = $1";
    match tx.row("children", sql, &[&who]).await? {
        Some(row) => get(&row, "children"),
        None => Ok(Vec::new()),
    }
}

/// Only the hand-ins can have too many rows here. They are refused and never cut off.
async fn list(
    tx: &Tx,
    sql: &'static str,
    params: &[Param<'_>],
    item: impl Fn(&Row) -> Result<Value, StoreError>,
) -> Result<Value, DataError> {
    let rows = tx.rows("list", sql, params).await?;
    if rows.len() > MOST_ITEMS {
        return Err(DataError::Refused(Refusal::AppRule));
    }
    let items = rows.iter().map(item).collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "items": items }))
}

fn text<'a>(row: &'a Row, column: &str) -> Result<&'a str, StoreError> {
    get(row, column)
}

fn assignment(row: &Row, contract: Contract) -> Result<Value, StoreError> {
    Ok(json!({
        "id": row_id(row, "id")?,
        "class": text(row, "class")?,
        "title": text(row, "title")?,
        "instructions": text(row, "instructions")?,
        (contract.due()): text(row, "due")?,
        "created_by": text(row, "created_by")?,
        "created_at": text(row, "created_at")?,
    }))
}

fn submission(row: &Row) -> Result<Value, StoreError> {
    Ok(json!({
        "id": row_id(row, "id")?,
        "assignment": row_id(row, "assignment")?,
        "pupil": text(row, "pupil")?,
        "work": text(row, "work")?,
        "submitted_at": text(row, "submitted_at")?,
    }))
}

fn message(row: &Row, contract: Contract) -> Result<Value, StoreError> {
    let shown = json!({
        "id": row_id(row, "id")?,
        "from": text(row, "from")?,
        "to": text(row, "to")?,
        "about_pupil": text(row, "about_pupil")?,
        "text": text(row, "text")?,
        "sent_at": text(row, "sent_at")?,
    });
    Ok(contract.message(shown, get(row, "teacher_only")?))
}
