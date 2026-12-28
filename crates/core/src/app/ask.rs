//! What a version asks for, held against the contract. What isn't in the contract never becomes a value here.

use super::contract::{Contract, Does, List, Word, Write};
use super::field::{IdKind, Kind};
use super::{ID, Row};
use crate::formats::class_app_v1::{ExtraRef, ExtraValue};
use crate::formats::release::OperationName;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// An unknown operation, filter or field, or a value of another type. Which one, only our tests learn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the contract has no such request: {0}")]
pub struct NotInContract(pub &'static str);

/// An operation of the contract with its values. It can only be made by `Contract::ask_read` and `ask_write`.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub(super) operation: OperationName,
    pub(super) values: Row,
}

impl Asked {
    pub fn operation(&self) -> &OperationName {
        &self.operation
    }

    /// The filters or the body, as they were sent.
    pub fn values(&self) -> &Row {
        &self.values
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppRead {
    Me,
    List(Asked),
    Extra(ExtraRef),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AppWrite {
    Change(Asked),
    PutExtra(ExtraRef, ExtraValue),
    DeleteExtra(ExtraRef),
}

impl AppWrite {
    /// The four parts of `contracts/save` that say what is saved. The same save sent twice has the same.
    pub fn content(&self, contract: &Contract) -> Value {
        let (operation, parameters, body) = match self {
            Self::Change(asked) => (asked.operation.as_str(), json!({}), json!(asked.values)),
            Self::PutExtra(extra, value) => (
                "extras.put",
                json!(extra),
                json!({ "value": value.as_json() }),
            ),
            Self::DeleteExtra(extra) => ("extras.delete", json!(extra), Value::Null),
        };
        json!({
            "contract": contract.name(),
            "operation": operation,
            "parameters": parameters,
            "body": body,
        })
    }
}

impl Contract {
    pub fn list(&self, asked: &Asked) -> Option<&List> {
        self.reads.get(&asked.operation)
    }

    pub fn write(&self, asked: &Asked) -> Option<&Write> {
        self.writes.get(&asked.operation)
    }

    /// The values are still text, as they stand in an address.
    pub fn ask_read(
        &self,
        operation: OperationName,
        filters: &BTreeMap<&str, &str>,
    ) -> Result<AppRead, NotInContract> {
        let list = self.reads.get(&operation);
        let list = list.ok_or(NotInContract("no such read"))?;
        let mut values = Map::new();
        for (name, text) in filters {
            let known = list.filters.iter().find(|filter| filter.as_str() == *name);
            let field = known.ok_or(NotInContract("no such filter"))?;
            let value = self.read_filter(&list.from, field, text);
            let value = value.ok_or(NotInContract("a filter has another type"))?;
            values.insert((*name).to_owned(), value);
        }
        Ok(AppRead::List(Asked { operation, values }))
    }

    fn read_filter(&self, table: &Word, field: &Word, text: &str) -> Option<Value> {
        if field.as_str() == ID {
            return self.ids_of(table).read(text);
        }
        let field = self.table(table)?.fields.get(field)?;
        field.read(text, self.ids_behind(&field.kind))
    }

    pub(super) fn ids_behind(&self, kind: &Kind) -> IdKind {
        match kind {
            Kind::Ref(to) => self.ids_of(to),
            Kind::Text { .. }
            | Kind::Whole { .. }
            | Kind::YesNo
            | Kind::Day
            | Kind::Time
            | Kind::OneOf(_) => IdKind::Number,
        }
    }

    /// Exactly the fields that the contract names, each with a value of its type.
    pub fn ask_write(
        &self,
        operation: OperationName,
        body: Row,
    ) -> Result<AppWrite, NotInContract> {
        let write = self.writes.get(&operation);
        let write = write.ok_or(NotInContract("no such save"))?;
        let mut expected: BTreeMap<&str, &Word> = BTreeMap::new();
        expected.extend(write.input.iter().map(|field| (field.as_str(), field)));
        if let Does::Update { saw } = &write.does {
            let id = body.get(ID).ok_or(NotInContract("no id"))?;
            if !self.ids_of(&write.table).accepts(id) {
                return Err(NotInContract("the id has another type"));
            }
            expected.extend(saw.iter().map(|field| ("from", field)));
        }
        let is_id = |name: &str| write.does != Does::Insert && name == ID;
        let table = self.table(&write.table).ok_or(NotInContract("no table"))?;
        for (name, value) in body.iter().filter(|(name, _)| !is_id(name)) {
            let field = expected.remove(name.as_str());
            let field = field.and_then(|field| table.fields.get(field));
            let field = field.ok_or(NotInContract("a field that isn't in the contract"))?;
            if !field.accepts(value, self.ids_behind(&field.kind)) {
                return Err(NotInContract("a field has another type"));
            }
        }
        if !expected.is_empty() {
            return Err(NotInContract("a field is missing"));
        }
        Ok(AppWrite::Change(Asked {
            operation,
            values: body,
        }))
    }
}
