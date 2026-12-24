//! Contract v2: the database changes of release 2, and both contracts on the changed data (spec 02, "An
//! older contract on newer data").
//!
//! There is one database and one set of rules. `v1` and `v2` are two ways to write the same rows down.
//! So the store is `v1::Postgres` for both.

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use yours_core::formats::release::{ContractName, FieldName, OperationKind, OperationName};
use yours_core::ports::live::StoreError;

/// `migrate` has to know it, as it knows the tables of release 1.
pub const CHANGE: &str = include_str!("change.sql");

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

/// For the time until this contract is built.
pub(crate) fn not_built() -> StoreError {
    StoreError::Failed {
        why: "contract v2 is not built yet".to_owned(),
    }
}

#[cfg(test)]
mod tests;
