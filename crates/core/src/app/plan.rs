//! May this person make this save, and what does it change? A store brings the rows that `Needs` names, and then does
//! what the `Plan` says. So the rules are the same in the fake and in the real database.

use super::ask::Asked;
use super::contract::{Contract, Does, Must, Right, Source, Word, Write};
use super::field::Kind;
use super::{ID, Roles, Row};
use crate::formats::class_app_v1::{MOST_SENT, MOST_SENT_TEXT};
use crate::ids::PersonId;
use crate::time::{TextTime, Time};
use serde_json::Value;
use std::collections::BTreeMap;

/// The rows that decide about a save.
#[derive(Debug, Clone, PartialEq)]
pub struct Needs {
    /// The row that is changed: its table and its id.
    pub row: Option<(Word, Value)>,
    /// The rows to which the input leads: the field, the table and the id.
    pub refs: Vec<(Word, Word, Value)>,
    /// Whose roles count.
    pub people: Vec<String>,
}

/// The same as they are now, in the transaction that saves.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub row: Option<Row>,
    /// By the field of the input.
    pub refs: BTreeMap<Word, Row>,
    pub roles: Roles,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    /// The new row, without its id. `made_by` and `made_at` are the fields by which the store finds what this person
    /// has made lately, and `size` is the text in the new row.
    Insert {
        table: Word,
        row: Row,
        made_by: Word,
        made_at: Word,
        size: usize,
    },
    /// The fields that change.
    Update { table: Word, id: Value, fields: Row },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotDone {
    /// A rule about the content.
    AgainstTheRules,
    /// Somebody has changed what the person saw.
    Changed,
}

/// Everything from which a value can come.
struct From<'a> {
    asked: &'a Asked,
    facts: &'a Facts,
    row: Option<&'a Row>,
    person: &'a PersonId,
    now: Time,
}

impl From<'_> {
    /// Null if there is nothing: no right and no rule holds for that.
    fn value(&self, source: &Source) -> Value {
        let found = match source {
            Source::Person => Some(self.person.as_str().into()),
            Source::Now => Some(String::from(TextTime(self.now)).into()),
            Source::Is(value) => Some(value.clone()),
            Source::Input(field) => self.asked.values.get(field.as_str()).cloned(),
            Source::Row(field) => self.row.and_then(|row| row.get(field.as_str()).cloned()),
            Source::Along(field, next) => {
                let row = self.facts.refs.get(field);
                row.and_then(|row| row.get(next.as_str()).cloned())
            }
        };
        found.unwrap_or_default()
    }

    fn all(&self, set: &BTreeMap<Word, Source>) -> Row {
        let values = set.iter();
        let values = values.map(|(field, source)| (field.as_str().to_owned(), self.value(source)));
        values.collect()
    }
}

impl Contract {
    pub fn needs(&self, write: &Write, asked: &Asked, person: &PersonId) -> Needs {
        let row = asked.values.get(ID).filter(|_| write.does != Does::Insert);
        let refs = write.input.iter().filter_map(|field| {
            let kind = &self.table(&write.table)?.fields.get(field)?.kind;
            let id = asked.values.get(field.as_str())?;
            let to = kind.leads_to().filter(|_| !id.is_null())?;
            Some((field.clone(), to.clone(), id.clone()))
        });
        let mut people = vec![person.as_str().to_owned()];
        for must in &write.must {
            if let Must::Member {
                person: Source::Input(field),
                ..
            } = must
            {
                let other = asked.values.get(field.as_str()).and_then(Value::as_str);
                people.extend(other.map(str::to_owned));
            }
        }
        Needs {
            row: row.map(|id| (write.table.clone(), id.clone())),
            refs: refs.collect(),
            people,
        }
    }
}

impl Needs {
    /// Is everything there that the save names? If not, it is refused like a save without a right.
    pub fn are_met(&self, facts: &Facts) -> bool {
        self.row.is_some() == facts.row.is_some()
            && self
                .refs
                .iter()
                .all(|(field, _, _)| facts.refs.contains_key(field))
    }
}

impl Write {
    /// Line 7 of the decision.
    pub fn is_allowed(&self, asked: &Asked, facts: &Facts, person: &PersonId, now: Time) -> bool {
        let row = facts.row.as_ref();
        let from = From {
            asked,
            facts,
            row,
            person,
            now,
        };
        self.who.iter().any(|right| match right {
            Right::Group { group, roles } => {
                facts.roles.is(person.as_str(), &from.value(group), roles)
            }
            Right::Person(fields) => fields.iter().any(|field| {
                let theirs = Source::Row(field.clone());
                let source = match self.does {
                    Does::Insert => self.set.get(field).unwrap_or(&theirs),
                    Does::Update { .. } => &theirs,
                };
                from.value(source).as_str() == Some(person.as_str())
            }),
        })
    }

    /// The rules about the content, and then the change. Only after `is_allowed` and the record of repeated saves.
    pub fn plan(
        &self,
        contract: &Contract,
        asked: &Asked,
        facts: &Facts,
        person: &PersonId,
        now: Time,
    ) -> Result<Plan, NotDone> {
        let row = facts.row.as_ref();
        let from = From {
            asked,
            facts,
            row,
            person,
            now,
        };
        if let Does::Update { saw: Some(field) } = &self.does {
            let is_the_same =
                asked.values.get("from") == row.and_then(|row| row.get(field.as_str()));
            if !is_the_same {
                return Err(NotDone::Changed);
            }
        }
        if !self.must.iter().all(|must| holds(must, &from)) {
            return Err(NotDone::AgainstTheRules);
        }
        let mut fields = from.all(&self.set);
        for field in &self.input {
            let value = asked.values.get(field.as_str()).cloned();
            fields.insert(field.as_str().to_owned(), value.unwrap_or_default());
        }
        let table = self.table.clone();
        match (&self.does, asked.values.get(ID)) {
            (Does::Update { .. }, Some(id)) => Ok(Plan::Update {
                table,
                id: id.clone(),
                fields,
            }),
            (Does::Update { .. }, None) => Err(NotDone::AgainstTheRules),
            (Does::Insert, _) => {
                let set_to = |source: &Source| {
                    let field = self.set.iter().find(|(_, one)| *one == source);
                    field
                        .map(|(field, _)| field.clone())
                        .ok_or(NotDone::AgainstTheRules)
                };
                Ok(Plan::Insert {
                    made_by: set_to(&Source::Person)?,
                    made_at: set_to(&Source::Now)?,
                    size: contract.size(&table, fields.keys().map(String::as_str), &fields),
                    row: fields,
                    table,
                })
            }
        }
    }

    /// The second new row, if there is one. `row` is the first one as it is after the change.
    pub fn also(
        &self,
        asked: &Asked,
        facts: &Facts,
        row: &Row,
        person: &PersonId,
        now: Time,
    ) -> Option<(&Word, Row)> {
        let also = self.also.as_ref()?;
        let row = Some(row);
        let from = From {
            asked,
            facts,
            row,
            person,
            now,
        };
        Some((&also.table, from.all(&also.set)))
    }
}

fn holds(must: &Must, from: &From<'_>) -> bool {
    match must {
        Must::Member { person, of, roles } => {
            let person = from.value(person);
            let is_one = |person| from.facts.roles.is(person, &from.value(of), roles);
            person.is_null() || person.as_str().is_some_and(is_one)
        }
        Must::NotMe(source) => from.value(source).as_str() != Some(from.person.as_str()),
        Must::Later(first, second) => match (from.value(first), from.value(second)) {
            // Both are written the same way, so their text has their order.
            (Value::String(first), Value::String(second)) => first > second,
            _ => true,
        },
    }
}

impl Contract {
    /// The text in these fields, in bytes: only what somebody typed counts.
    pub fn size<'a>(
        &self,
        table: &Word,
        fields: impl Iterator<Item = &'a str>,
        row: &Row,
    ) -> usize {
        let table = self.table(table);
        let is_text = |name: &str| {
            let field = table.and_then(|table| {
                let mut all = table.fields.iter();
                all.find(|(field, _)| field.as_str() == name)
            });
            field.is_some_and(|(_, field)| matches!(field.kind, Kind::Text { .. }))
        };
        let texts = fields.filter(|name| is_text(name));
        let texts = texts.filter_map(|name| row.get(name)?.as_str());
        texts.map(str::len).sum()
    }
}

/// May this person make one more row? `before` is what they made in this table in the last 24 hours: how many rows,
/// and how much text.
pub fn has_room(before: (usize, usize), size: usize) -> bool {
    before.0 < MOST_SENT && before.1 + size <= MOST_SENT_TEXT
}
