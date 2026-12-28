//! Line 7 of the access decision, for saves: may this person do this at all? The rows that the
//! answer depends on stay as they are until the save has ended.

use super::pool::{Param, Tx, damaged, get, number};
use std::collections::BTreeMap;
use yours_core::access::{Refusal, Role};
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::ids::PersonId;
use yours_core::ports::live::{DataError, StoreError};

fn role(text: &str) -> Result<Role, StoreError> {
    match text {
        "pupil" => Ok(Role::Pupil),
        "teacher" => Ok(Role::Teacher),
        "parent" => Ok(Role::Parent),
        _ => Err(damaged("a person has an unknown role")),
    }
}

/// Without a lock, for reads. `None`: nobody has this ID.
pub async fn look(tx: &Tx, person: &PersonId) -> Result<Option<Role>, StoreError> {
    let sql = "SELECT role FROM people WHERE id = $1";
    let row = tx.row("role", sql, &[&person.as_str()]).await?;
    row.map(|row| role(get(&row, "role")?)).transpose()
}

/// Everybody in the school. An error says nothing about whom it is about, because it ends up in the log.
pub async fn names(tx: &Tx) -> Result<BTreeMap<PersonId, String>, StoreError> {
    let rows = tx.rows("names", "SELECT id, name FROM people", &[]).await?;
    if rows.is_empty() {
        return Err(damaged("there is nobody in the school"));
    }
    let names = rows.iter().map(|row| {
        let id = PersonId::new(get::<String>(row, "id")?);
        let id = id.map_err(|_| damaged("a person has an ID that is none"))?;
        Ok((id, get(row, "name")?))
    });
    names.collect()
}

/// Is there such a row? The SQL locks what it finds.
async fn holds(tx: &Tx, sql: &'static str, params: &[Param<'_>]) -> Result<bool, StoreError> {
    Ok(!tx.rows("rights", sql, params).await?.is_empty())
}

/// `teacher_only`: nobody but the two people themselves shall read the message. Only a pupil may ask for
/// that.
pub async fn check(
    tx: &Tx,
    person: &PersonId,
    write: &Write,
    teacher_only: bool,
) -> Result<(), DataError> {
    let who = person.as_str();
    let sql = "SELECT role FROM people WHERE id = $1 FOR SHARE";
    let row = tx.row("role", sql, &[&who]).await?;
    let row = row.ok_or(DataError::Refused(Refusal::AppRule))?;
    let role = role(get(&row, "role")?)?;

    let allowed = match write {
        Write::CreateAssignment(new) => {
            let sql = "SELECT id FROM classes WHERE id = $1 AND $2 = ANY (teachers) FOR SHARE";
            holds(tx, sql, &[&new.class.as_str(), &who]).await?
        }
        Write::CreateSubmission(new) => {
            let sql = "SELECT classes.id FROM assignments
                 JOIN classes ON classes.id = assignments.class
                 WHERE assignments.id = $1 AND $2 = ANY (classes.pupils) FOR SHARE";
            let assignment = number(new.assignment.into())?;
            role == Role::Pupil && holds(tx, sql, &[&assignment, &who]).await?
        }
        Write::CreateMessage(new) => {
            (role == Role::Pupil || !teacher_only) && may_send(tx, who, role, new).await?
        }
        Write::PutExtra(..) | Write::DeleteExtra(_) => true,
    };
    if allowed {
        Ok(())
    } else {
        Err(DataError::Refused(Refusal::AppRule))
    }
}

async fn may_send(tx: &Tx, who: &str, role: Role, new: &NewMessage) -> Result<bool, StoreError> {
    let (to, about) = (new.to.as_str(), new.about_pupil.as_str());
    match role {
        Role::Pupil => Ok(about == who && teaches(tx, to, who).await?),
        Role::Teacher => {
            let sql = "SELECT person FROM parents
                 WHERE person = $1 AND $2 = ANY (children) FOR SHARE";
            Ok(teaches(tx, who, about).await?
                && (to == about || holds(tx, sql, &[&to, &about]).await?))
        }
        Role::Parent | Role::Of(_) => Ok(false),
    }
}

async fn teaches(tx: &Tx, teacher: &str, pupil: &str) -> Result<bool, StoreError> {
    let sql = "SELECT id FROM classes
         WHERE $1 = ANY (teachers) AND $2 = ANY (pupils) ORDER BY id FOR SHARE";
    holds(tx, sql, &[&teacher, &pupil]).await
}
