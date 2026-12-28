//! Which rows somebody sees, and how a list of them looks.

use super::contract::{Contract, List, Right, Source, TooLong, Word};
use super::field::Kind;
use super::{ID, Roles, Row};
use crate::formats::class_app_v1::{MOST_ITEMS, MOST_LIST_TEXT};
use crate::ids::PersonId;
use crate::time::{TextTime, Time};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// One reason why somebody sees a row: this field has one of these values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    pub field: Word,
    pub values: Vec<String>,
}

impl Reach {
    pub fn has(&self, row: &Row) -> bool {
        let value = row.get(self.field.as_str()).and_then(Value::as_str);
        value.is_some_and(|value| self.values.iter().any(|one| one == value))
    }
}

/// The list is too long, and its owner said that it is never cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyRows;

impl List {
    /// The fields that give a right, in the order of `reach`.
    pub fn rights(&self) -> Vec<&Word> {
        let mut fields = Vec::new();
        for right in &self.who {
            match right {
                Right::Group {
                    group: Source::Row(field),
                    ..
                } => fields.push(field),
                // The check of the contract has refused it.
                Right::Group { .. } => {}
                Right::Person(all) => fields.extend(all),
            }
        }
        fields
    }

    /// Everything that this person sees. A row without any of these is as if it weren't there.
    pub fn reach(&self, person: &PersonId, roles: &Roles) -> Vec<Reach> {
        let mut all = Vec::new();
        for right in &self.who {
            match right {
                Right::Group {
                    group: Source::Row(field),
                    roles: any_of,
                } => all.push(Reach {
                    field: field.clone(),
                    values: roles.groups(person.as_str(), any_of),
                }),
                // The check of the contract has refused it.
                Right::Group { .. } => {}
                Right::Person(fields) => all.extend(fields.iter().map(|field| Reach {
                    field: field.clone(),
                    values: vec![person.as_str().to_owned()],
                })),
            }
        }
        all
    }

    /// The most rows that a store has to bring: one more than the list may have.
    pub fn most_rows(&self) -> usize {
        self.newest_rows.unwrap_or(MOST_ITEMS)
    }

    /// `rows` are all that this person sees and that fit the filters, or enough of the newest ones to see that there
    /// are too many. The highest id comes first.
    pub fn cut(&self, contract: &Contract, rows: Vec<Row>) -> Result<Vec<Row>, TooManyRows> {
        let mut text = 0;
        let mut kept = Vec::new();
        for row in rows {
            text += contract.size(&self.from, self.show.iter().map(Word::as_str), &row);
            if kept.len() == self.most_rows() || text > MOST_LIST_TEXT {
                match self.too_long {
                    TooLong::Newest => break,
                    TooLong::Refuse => return Err(TooManyRows),
                }
            }
            kept.push(row);
        }
        kept.sort_by(|one, other| {
            let fields = self.order.iter().map(Word::as_str);
            let mut orders = fields.map(|field| compare(one.get(field), other.get(field)));
            orders
                .find(|order| order.is_ne())
                .unwrap_or(Ordering::Equal)
        });
        Ok(kept)
    }

    /// The rows of other tables that `with` shows: the field, the table to which it leads, and the ids.
    pub fn looks_up(&self, contract: &Contract, rows: &[Row]) -> Vec<(Word, Word, Vec<Value>)> {
        let table = contract.table(&self.from);
        let all = self.with.keys().filter_map(|field| {
            let Kind::Ref(to) = &table?.fields.get(field)?.kind else {
                return None;
            };
            let ids = rows.iter().filter_map(|row| row.get(field.as_str()));
            let mut ids: Vec<Value> = ids.filter(|id| !id.is_null()).cloned().collect();
            ids.sort_by(|one, other| compare(Some(one), Some(other)));
            ids.dedup();
            Some((field.clone(), to.clone(), ids))
        });
        all.collect()
    }

    /// The answer. `others` are the rows that `looks_up` named, by field.
    pub fn answer(&self, rows: &[Row], others: &BTreeMap<Word, Vec<Row>>) -> Value {
        let items = rows.iter().map(|row| {
            let mut item = Row::new();
            item.insert(ID.to_owned(), field(row, ID));
            for name in &self.show {
                let value = field(row, name.as_str());
                let shown = self.with.get(name).filter(|_| !value.is_null());
                let shown = shown.map(|fields| {
                    let mut other = others.get(name).into_iter().flatten();
                    let other = other.find(|other| other.get(ID) == Some(&value));
                    with_id(&value, other, fields)
                });
                item.insert(name.as_str().to_owned(), shown.unwrap_or(value));
            }
            Value::Object(item)
        });
        json!({ "items": items.collect::<Vec<_>>() })
    }
}

fn field(row: &Row, name: &str) -> Value {
    row.get(name).cloned().unwrap_or_default()
}

fn with_id(id: &Value, row: Option<&Row>, fields: &[Word]) -> Value {
    let mut shown = Row::new();
    shown.insert(ID.to_owned(), id.clone());
    for name in fields {
        let value = row.map(|row| field(row, name.as_str()));
        shown.insert(name.as_str().to_owned(), value.unwrap_or_default());
    }
    Value::Object(shown)
}

/// Null comes last, and text goes by its bytes.
fn compare(one: Option<&Value>, other: Option<&Value>) -> Ordering {
    let of = |value: Option<&Value>| match value {
        Some(Value::Bool(yes)) => (0, i64::from(*yes), String::new()),
        Some(Value::Number(number)) => (0, number.as_i64().unwrap_or(i64::MAX), String::new()),
        Some(Value::String(text)) => (0, 0, text.clone()),
        Some(Value::Null | Value::Array(_) | Value::Object(_)) | None => (1, 0, String::new()),
    };
    of(one).cmp(&of(other))
}

impl Contract {
    /// `me.get`: `person` is their row, `groups` the rows of their groups.
    pub fn me(&self, person: &Row, groups: &[Row], roles: &Roles, now: Time) -> Value {
        let id = field(person, ID);
        let theirs = roles.all(id.as_str().unwrap_or_default());
        let theirs = theirs.map(|(group, role)| {
            let group_id = Value::from(group);
            let row = groups.iter().find(|row| row.get(ID) == Some(&group_id));
            let mut shown = with_id(&group_id, row, &self.me.group);
            if let Value::Object(fields) = &mut shown {
                fields.insert("role".to_owned(), role.into());
            }
            shown
        });
        json!({
            "person": with_id(&id, Some(person), &self.me.person),
            "now": TextTime(now),
            "groups": theirs.collect::<Vec<_>>(),
        })
    }
}
