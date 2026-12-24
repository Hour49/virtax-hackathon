//! Contract v2: the database changes of release 2, and both contracts on the changed data (spec 02, "An
//! older contract on newer data").
//!
//! There is one database and one set of rules. `v1` and `v2` are two ways to write the same rows down.
//! So the store is `v1::Postgres` for both.

use crate::v1::pool::Tx;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use yours_core::access::Refusal;
use yours_core::formats::release::{ContractName, FieldName, OperationKind, OperationName};
use yours_core::formats::{class_app_v1, class_app_v2};
use yours_core::ports::live::{DataError, StoreError};

/// `migrate` has to know it, as it knows the tables of release 1.
pub const CHANGE: &str = include_str!("change.sql");
/// How the release names it.
pub const CHANGE_ID: &str = "class-app-v2";

const RENAMES: &str = include_str!("renames.json");

/// An operation of release 2 with another name, or other fields, than in release 1. The owner has to read it before it
/// goes into a release: only then it is a `Rename`, with their name and the time.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposedRename {
    pub from_contract: ContractName,
    pub to_contract: ContractName,
    pub from: OperationName,
    pub to: OperationName,
    pub kind: OperationKind,
    /// As in `Rename`.
    #[serde(default)]
    pub renamed_fields: BTreeMap<FieldName, FieldName>,
    #[serde(default)]
    pub new_fields: BTreeMap<FieldName, Value>,
    /// Why both are the same operation.
    pub why: String,
}

pub fn proposed_renames() -> Result<Vec<ProposedRename>, serde_json::Error> {
    serde_json::from_str(RENAMES)
}

/// Which release's change the data has had last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Data {
    Release1,
    Release2,
}

impl Data {
    /// From the tables themselves, in the transaction that uses them. The live release says nothing
    /// about it between the change and the switch.
    pub async fn of(tx: &Tx) -> Result<Self, StoreError> {
        let sql = "SELECT 1 FROM pg_attribute WHERE attrelid = 'messages'::regclass
             AND attname = 'teacher_only' AND NOT attisdropped";
        let column = tx.row("format of the data", sql, &[]).await?;
        Ok(match column {
            Some(_) => Self::Release2,
            None => Self::Release1,
        })
    }
}

/// How the app that asks writes a row down. It decides about names only, never about who may see what.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Contract {
    V1,
    V2,
}

impl Contract {
    /// Contract 2 on data that has not been changed is refused like an address that we don't have.
    pub fn is_served_from(self, data: Data) -> Result<(), DataError> {
        match (self, data) {
            (Self::V1, _) | (Self::V2, Data::Release2) => Ok(()),
            (Self::V2, Data::Release1) => Err(DataError::Refused(Refusal::OperationNotAllowed)),
        }
    }

    /// The name of the time by which an assignment is due.
    pub fn due(self) -> &'static str {
        match self {
            Self::V1 => "deadline",
            Self::V2 => "due_at",
        }
    }

    /// Contract 1 has no field for it. What it shows is still true: whoever gets the row may read it.
    pub fn message(self, mut row: Value, teacher_only: bool) -> Value {
        if let (Self::V2, Value::Object(fields)) = (self, &mut row) {
            fields.insert("teacher_only".to_owned(), teacher_only.into());
        }
        row
    }
}

/// A save in the contract in which it was asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Asked<'a> {
    V1(&'a class_app_v1::Write),
    V2(&'a class_app_v2::Write),
}

impl Asked<'_> {
    pub fn contract(self) -> Contract {
        match self {
            Self::V1(_) => Contract::V1,
            Self::V2(_) => Contract::V2,
        }
    }

    /// For the rules that both contracts share.
    pub fn in_v1(self) -> class_app_v1::Write {
        match self {
            Self::V1(write) => write.clone(),
            Self::V2(write) => write.in_v1(),
        }
    }

    pub fn is_teacher_only(self) -> bool {
        matches!(self, Self::V2(class_app_v2::Write::CreateMessage(new)) if new.teacher_only)
    }

    /// What `contracts/save` says differently for it than for `in_v1`: the contract, the name and the
    /// fields in which it was asked for. So the same save in two contracts is not the same content.
    pub fn differs_from_v1(self) -> Result<Vec<(&'static str, Value)>, serde_json::Error> {
        use class_app_v2::Write;
        let Self::V2(write) = self else {
            return Ok(Vec::new());
        };
        let mut parts = vec![("contract", "class-app-v2".into())];
        match write {
            Write::ScheduleAssignment(new) => {
                parts.push(("operation", "assignments.schedule".into()));
                parts.push(("body", serde_json::to_value(new)?));
            }
            Write::CreateMessage(new) => parts.push(("body", serde_json::to_value(new)?)),
            Write::CreateSubmission(_) | Write::PutExtra(..) | Write::DeleteExtra(_) => {}
        }
        Ok(parts)
    }
}

#[cfg(test)]
mod tests;
