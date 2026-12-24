//! What a person may read. Each list has its rule in its `WHERE`.

use super::pool::{Param, Tx, get, number};
use super::release::live_release;
use super::rights::{Role, role};
use super::saves::row_id;
use super::{access, extras, me};
use serde_json::{Value, json};
use tokio_postgres::Row;
use yours_core::access::{Arrived, Refusal};
use yours_core::formats::class_app_v1::Read;
use yours_core::ids::PersonId;
use yours_core::ports::live::{DataError, StoreError};
use yours_core::time::Time;

/// The most rows in one answer. The queries ask for one more, to see that there are too many.
const MOST_ITEMS: usize = 1000;

const ASSIGNMENTS: &str = r#"
    SELECT a.id, a.class, a.title, a.instructions, a.deadline, a.created_by, a.created_at
    FROM assignments a JOIN classes c ON c.id = a.class
    WHERE ($1 = ANY (c.teachers) OR c.pupils && $2) AND ($3::text IS NULL OR a.class = $3)
    ORDER BY a.deadline COLLATE "C", a.id LIMIT 1001"#;
/// $1 are the pupils whose work the person sees, $2 is the person if they teach.
const SUBMISSIONS: &str = r#"
    SELECT s.id, s.assignment, s.pupil, s.work, s.submitted_at
    FROM submissions s
    WHERE (s.pupil = ANY ($1) OR EXISTS (
            SELECT 1 FROM assignments a JOIN classes c ON c.id = a.class
            WHERE a.id = s.assignment AND $2::text = ANY (c.teachers)))
        AND ($3::bigint IS NULL OR s.assignment = $3) AND ($4::text IS NULL OR s.pupil = $4)
    ORDER BY s.assignment, s.pupil COLLATE "C", s.id LIMIT 1001"#;
const MESSAGES: &str = r#"
    SELECT id, "from", "to", about_pupil, text, sent_at
    FROM messages
    WHERE ("from" = ANY ($1) OR "to" = ANY ($1)) AND ($2::text IS NULL OR about_pupil = $2)
    ORDER BY sent_at COLLATE "C", id LIMIT 1001"#;

pub async fn read(tx: &Tx, from: &Arrived, read: &Read, now: Time) -> Result<Value, DataError> {
    let person = from.person();
    let access = access::look(tx, person).await?;
    let access = access.ok_or(DataError::Refused(Refusal::NotCurrent))?;
    let live = live_release(tx).await?;
    let admitted = from
        .admit(&access, &live, now)
        .map_err(DataError::Refused)?;
    admitted.may_read(read).map_err(DataError::Refused)?;

    if let Read::Extra(extra) = read {
        let trial = access.stored_trial().filter(|_| admitted.is_trial());
        let trial = trial.map(|trial| trial.epoch);
        return Ok(match extras::find(tx, person, extra, trial).await? {
            Some(value) => json!({ "found": true, "value": value }),
            None => json!({ "found": false }),
        });
    }
    app_data(tx, person, read, now).await
}

async fn app_data(tx: &Tx, person: &PersonId, read: &Read, now: Time) -> Result<Value, DataError> {
    let who = person.as_str();
    let sql = "SELECT role FROM people WHERE id = $1";
    let row = tx.row("role", sql, &[&who]).await?;
    let row = row.ok_or(DataError::Refused(Refusal::AppRule))?;
    let role = role(get(&row, "role")?)?;
    let children = children(tx, who).await?;
    let mut family = children.clone();
    family.push(who.to_owned());

    match read {
        Read::Me => Ok(me::me(tx, who, role, &children, now).await?),
        Read::Assignments { class } => {
            let class = class.as_ref().map(|class| class.as_str());
            list(tx, ASSIGNMENTS, &[&who, &family, &class], assignment).await
        }
        Read::Submissions { assignment, pupil } => {
            let assignment = assignment.map(|id| number(id.into())).transpose()?;
            let pupil = pupil.as_ref().map(|pupil| pupil.as_str());
            let (pupils, teacher) = match role {
                Role::Pupil => (vec![who.to_owned()], None),
                Role::Parent => (children, None),
                Role::Teacher => (Vec::new(), Some(who)),
            };
            let params: [Param<'_>; 4] = [&pupils, &teacher, &assignment, &pupil];
            list(tx, SUBMISSIONS, &params, submission).await
        }
        Read::Messages { about_pupil } => {
            let about = about_pupil.as_ref().map(|pupil| pupil.as_str());
            list(tx, MESSAGES, &[&family, &about], message).await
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

/// Too many rows are refused, never cut off.
async fn list(
    tx: &Tx,
    sql: &'static str,
    params: &[Param<'_>],
    item: fn(&Row) -> Result<Value, StoreError>,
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

fn assignment(row: &Row) -> Result<Value, StoreError> {
    Ok(json!({
        "id": row_id(row, "id")?,
        "class": text(row, "class")?,
        "title": text(row, "title")?,
        "instructions": text(row, "instructions")?,
        "deadline": text(row, "deadline")?,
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

fn message(row: &Row) -> Result<Value, StoreError> {
    Ok(json!({
        "id": row_id(row, "id")?,
        "from": text(row, "from")?,
        "to": text(row, "to")?,
        "about_pupil": text(row, "about_pupil")?,
        "text": text(row, "text")?,
        "sent_at": text(row, "sent_at")?,
    }))
}
