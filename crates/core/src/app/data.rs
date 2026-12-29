//! `data.json`: the invented people and rows of a package, and the time of its test worlds.

use super::contract::{Contract, Table, Word};
use super::field::Kind;
use super::{ID, PEOPLE, Row};
use crate::formats::FormatOne;
use crate::ids::PersonId;
use crate::time::{TextTime, Time};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Rows that fit their contract. They come from `Data::read`, or from there by `Step::data`.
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

    pub(super) fn with_tables(&self, tables: BTreeMap<Word, Vec<Row>>) -> Self {
        let now = self.now;
        Self { now, tables }
    }

    /// As `data.json` has it.
    pub fn text(&self) -> String {
        let now = TextTime(self.now);
        json!({ "version": 1, "now": now, "tables": self.tables }).to_string()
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

    fn ids(&self, contract: &Contract) -> Result<Ids, BadData> {
        let mut ids = Ids::new();
        for (table, rows) in &self.tables {
            let Some(known) = contract.table(table) else {
                return bad(table, "the contract has no such table");
            };
            for row in rows {
                let id = row.get(ID).filter(|id| known.id.accepts(id));
                let Some(id) = id else {
                    return bad(table, "a row has no id, or one of another type");
                };
                let its_group = group(contract, known, row).cloned();
                let before = ids.insert((table.clone(), id.to_string()), its_group);
                if before.is_some() {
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

/// Every row that is there, by its table and id, with the group that it belongs to.
type Ids = BTreeMap<(Word, String), Option<Value>>;

fn group<'a>(contract: &Contract, table: &Table, row: &'a Row) -> Option<&'a Value> {
    let group = row.get(contract.group_field(table)?.as_str());
    group.filter(|group| !group.is_null())
}

/// Every field once, with a value of its type, and each `ref` leads to a row.
fn fits(contract: &Contract, name: &Word, row: &Row, ids: &Ids) -> Result<(), BadData> {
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
            if value.is_null() {
                continue;
            }
            let Some(its_group) = ids.get(&(to.clone(), value.to_string())) else {
                return bad(place(), format!("{field} leads to no row"));
            };
            // Every right looks at the group of one row, so what hangs together is in one group.
            if its_group.is_some() && its_group.as_ref() != group(contract, table, row) {
                return bad(place(), format!("{field} leads into another group"));
            }
        }
    }
    if row.len() != table.fields.len() + 1 {
        return bad(place(), "it has a field that the contract doesn't have");
    }
    Ok(())
}
