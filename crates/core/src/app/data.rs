//! `data.json`: the invented people and rows of a package, and the time of its test worlds.

use super::contract::{Contract, Word};
use super::field::Kind;
use super::{ID, PEOPLE, Row};
use crate::formats::FormatOne;
use crate::ids::PersonId;
use crate::time::{TextTime, Time};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Rows that fit their contract. It can only be made by `Data::read`.
#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub now: Time,
    tables: BTreeMap<Word, Vec<Row>>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{place}: {why}")]
pub struct BadData {
    pub place: String,
    pub why: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Form {
    #[serde(rename = "version")]
    _format: FormatOne,
    now: TextTime,
    tables: BTreeMap<Word, Vec<Row>>,
}

fn bad<T>(place: impl ToString, why: impl ToString) -> Result<T, BadData> {
    let (place, why) = (place.to_string(), why.to_string());
    Err(BadData { place, why })
}

impl Data {
    pub fn read(text: &str, contract: &Contract) -> Result<Self, BadData> {
        let form: Form = serde_json::from_str(text).or_else(|error| bad("data", error))?;
        let data = Self {
            now: form.now.0,
            tables: form.tables,
        };
        let ids = data.ids(contract)?;
        for (table, rows) in &data.tables {
            for row in rows {
                fits(contract, table, row, &ids)?;
            }
            data.check_unique(contract, table)?;
        }
        if data.rows(PEOPLE).is_empty() {
            return bad(PEOPLE, "there is nobody");
        }
        Ok(data)
    }

    pub fn rows(&self, table: &str) -> &[Row] {
        let mut tables = self.tables.iter();
        let found = tables.find(|(name, _)| name.as_str() == table);
        found.map_or(&[], |(_, rows)| rows)
    }

    /// Everybody in it, in the order of the file.
    pub fn people(&self) -> impl Iterator<Item = (PersonId, &Row)> {
        let people = self.rows(PEOPLE).iter();
        people.filter_map(|row| {
            let id = PersonId::new(row.get(ID)?.as_str()?).ok()?;
            Some((id, row))
        })
    }

    fn ids(&self, contract: &Contract) -> Result<BTreeSet<(Word, String)>, BadData> {
        let mut ids = BTreeSet::new();
        for (table, rows) in &self.tables {
            let Some(known) = contract.table(table) else {
                return bad(table, "the contract has no such table");
            };
            for row in rows {
                let id = row.get(ID).filter(|id| known.id.accepts(id));
                let Some(id) = id else {
                    return bad(table, "a row has no id, or one of another type");
                };
                if !ids.insert((table.clone(), id.to_string())) {
                    return bad(table, format!("the id {id} is there twice"));
                }
            }
        }
        Ok(ids)
    }

    fn check_unique(&self, contract: &Contract, table: &Word) -> Result<(), BadData> {
        let unique = contract.table(table).map(|table| table.unique.as_slice());
        for fields in unique.unwrap_or_default() {
            let mut seen = BTreeSet::new();
            for row in self.rows(table.as_str()) {
                let these: Vec<_> = fields.iter().map(|field| row.get(field.as_str())).collect();
                if !seen.insert(format!("{these:?}")) {
                    return bad(table, "two rows are equal in fields that are `unique`");
                }
            }
        }
        Ok(())
    }
}

/// Every field once, with a value of its type, and each `ref` leads to a row.
fn fits(
    contract: &Contract,
    name: &Word,
    row: &Row,
    ids: &BTreeSet<(Word, String)>,
) -> Result<(), BadData> {
    let place = || format!("{name} {}", row.get(ID).unwrap_or(&Value::Null));
    let Some(table) = contract.table(name) else {
        return bad(name, "the contract has no such table");
    };
    for (field, kind) in &table.fields {
        let Some(value) = row.get(field.as_str()) else {
            return bad(place(), format!("{field} is missing"));
        };
        if !kind.accepts(value, contract.ids_behind(&kind.kind)) {
            return bad(place(), format!("{field} has another type"));
        }
        if let Kind::Ref(to) = &kind.kind {
            let leads = value.is_null() || ids.contains(&(to.clone(), value.to_string()));
            if !leads {
                return bad(place(), format!("{field} leads to no row"));
            }
        }
    }
    if row.len() != table.fields.len() + 1 {
        return bad(place(), "it has a field that the contract doesn't have");
    }
    Ok(())
}
