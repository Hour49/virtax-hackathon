//! The contracts of an app, one after the other, and how a request of an older one is asked of newer tables (spec 10,
//! "The next contract"). Only names change on the way. What is allowed is said by the contract of the tables alone.

use super::ask::{AppRead, AppWrite, Asked};
use super::check::BadContract;
use super::contract::{Contract, Does, List, Scope, Table, TooLong, Word, Write};
use super::data::Data;
use super::{ID, PEOPLE, Row};
use crate::formats::release::{
    ContractName, ContractVersion, FieldName, OperationKind, OperationName, RenamedOperation,
};
use crate::ids::Hash;
use crate::text::Invalid;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The oldest comes first, and each fits to the one before it. There is always one at least.
#[derive(Debug, Clone, PartialEq)]
pub struct Contracts {
    first: Arc<Contract>,
    later: Vec<Arc<Contract>>,
}

impl From<Arc<Contract>> for Contracts {
    fn from(first: Arc<Contract>) -> Self {
        let later = Vec::new();
        Self { first, later }
    }
}

/// From one contract to the next one.
#[derive(Debug, Clone, Copy)]
pub struct Step<'a> {
    pub old: &'a Contract,
    pub new: &'a Contract,
}

/// From the contract of a request to the one of the tables, which is the same or a later one.
#[derive(Debug, Clone, Copy)]
pub struct Way<'a> {
    contracts: &'a Contracts,
    asked: usize,
    tables: usize,
}

impl Contracts {
    /// Adds the next contract, if all that an old version asks for is still there. The error names the place in `next`.
    pub fn and_then(mut self, next: Arc<Contract>) -> Result<Self, BadContract> {
        let step = Step {
            old: self.newest(),
            new: &next,
        };
        step.check()?;
        self.later.push(next);
        Ok(self)
    }

    pub fn first(&self) -> &Arc<Contract> {
        &self.first
    }

    pub fn newest(&self) -> &Arc<Contract> {
        self.later.last().unwrap_or(&self.first)
    }

    pub fn all(&self) -> impl Iterator<Item = &Arc<Contract>> {
        std::iter::once(&self.first).chain(&self.later)
    }

    pub fn numbered(&self, number: ContractVersion) -> Option<&Arc<Contract>> {
        self.all().find(|contract| contract.number == number)
    }

    pub fn named(&self, name: &ContractName) -> Option<&Arc<Contract>> {
        self.all().find(|contract| contract.name() == name.as_str())
    }

    /// Where the contract with this hash stands.
    pub fn place(&self, hash: &Hash) -> Option<usize> {
        self.all().position(|contract| contract.hash() == *hash)
    }

    /// The steps from the first contract to the newest.
    pub fn steps(&self) -> impl Iterator<Item = Step<'_>> {
        let pairs = self.all().zip(&self.later);
        pairs.map(|(old, new)| Step { old, new })
    }

    /// The operations whose fields have other names in this contract than in an older one, or that have new ones: for the
    /// comparison of an update. One that is the same in both is not there.
    pub fn renames_to(&self, number: ContractVersion) -> Result<Vec<RenamedOperation>, Invalid> {
        let Some(tables) = self.all().position(|contract| contract.number == number) else {
            return Ok(Vec::new());
        };
        let mut renames = Vec::new();
        for (asked, old) in self.all().enumerate().take(tables) {
            let way = Way {
                contracts: self,
                asked,
                tables,
            };
            let reads = old.reads.iter().map(|(name, list)| {
                let fields = list.filters.iter().collect();
                (name, OperationKind::Read, &list.from, fields)
            });
            let writes = old.writes.iter().map(|(name, write)| {
                let fields: Vec<_> = write.input.iter().collect();
                (name, OperationKind::Write, &write.table, fields)
            });
            for (name, kind, table, fields) in reads.chain(writes) {
                let mut rename = RenamedOperation {
                    from_contract: ContractName::new(old.name())?,
                    to_contract: ContractName::new(format!("{}-v{}", old.app, u64::from(number)))?,
                    from: name.clone(),
                    to: name.clone(),
                    kind,
                    renamed_fields: BTreeMap::new(),
                    new_fields: BTreeMap::new(),
                };
                // Each with its name on the way, from the old contract on.
                let mut said: Vec<_> = fields.iter().map(|field| (Some(*field), *field)).collect();
                for step in way.steps() {
                    for (_, now) in &mut said {
                        *now = step.name_now(table, now);
                    }
                    if kind == OperationKind::Write {
                        said.extend(step.unsaid(name).into_iter().map(|field| (None, field)));
                    }
                }
                for (before, now) in said {
                    let now = FieldName::new(now.as_str())?;
                    match before {
                        Some(before) if before.as_str() == now.as_str() => {}
                        Some(before) => {
                            let before = FieldName::new(before.as_str())?;
                            rename.renamed_fields.insert(before, now);
                        }
                        None => drop(rename.new_fields.insert(now, Value::Null)),
                    }
                }
                if !(rename.renamed_fields.is_empty() && rename.new_fields.is_empty()) {
                    renames.push(rename);
                }
            }
        }
        Ok(renames)
    }

    /// For a request of the contract `asked` on the tables of the contract at `tables`. `None`: the tables are older
    /// than the contract, or it is not ours.
    pub fn way(&self, asked: &ContractName, tables: usize) -> Option<Way<'_>> {
        let is_it = |contract: &Arc<Contract>| contract.name() == asked.as_str();
        let asked = self.all().position(is_it)?;
        (asked <= tables).then_some(Way {
            contracts: self,
            asked,
            tables,
        })
    }
}

impl<'a> Way<'a> {
    fn steps(&self) -> impl DoubleEndedIterator<Item = Step<'a>> + use<'a> {
        let steps: Vec<_> = self.contracts.steps().collect();
        let ours = steps.into_iter().enumerate();
        let between = self.asked..self.tables;
        let ours = ours.filter(|(place, _)| between.contains(place));
        ours.map(|(_, step)| step).collect::<Vec<_>>().into_iter()
    }

    fn contract(&self) -> &Contract {
        let asked = self.contracts.all().nth(self.asked);
        asked.unwrap_or(&self.contracts.first)
    }

    /// `None`: the contract of the request has no such list, whatever a later one has.
    pub fn read(&self, read: &AppRead) -> Option<AppRead> {
        if let AppRead::List(asked) = read {
            self.contract().list(asked)?;
        }
        Some(
            self.steps()
                .fold(read.clone(), |read, step| step.read(read)),
        )
    }

    /// `None`: the contract of the request has no such save.
    pub fn write(&self, write: &AppWrite) -> Option<AppWrite> {
        if let AppWrite::Change(asked) = write {
            self.contract().write(asked)?;
        }
        Some(
            self.steps()
                .fold(write.clone(), |write, step| step.write(write)),
        )
    }

    /// The answer of the tables' contract, as the version expects it.
    pub fn read_answer(&self, read: &AppRead, answer: Value) -> Value {
        self.steps()
            .rev()
            .fold(answer, |answer, step| step.read_answer(read, answer))
    }

    pub fn saved_answer(&self, write: &AppWrite, answer: Value) -> Value {
        self.steps()
            .rev()
            .fold(answer, |answer, step| step.saved_answer(write, answer))
    }

    /// What a save says, in the words in which it was asked for. So the same save has the same content before and after
    /// a change of the tables.
    pub fn content(&self, write: &AppWrite) -> Value {
        write.content(self.contract())
    }
}

type Checked<T = ()> = Result<T, BadContract>;

fn no<T>(place: impl ToString, why: impl Into<String>) -> Checked<T> {
    Err(BadContract {
        place: place.to_string(),
        why: why.into(),
    })
}

fn rule(holds: bool, place: impl ToString, why: &str) -> Checked {
    if holds { Ok(()) } else { no(place, why) }
}

impl<'a> Step<'a> {
    /// How the new contract calls this field of the old one. One that it doesn't rename keeps its name.
    pub fn name_now(&self, table: &Word, field: &'a Word) -> &'a Word {
        let fields = self.new.table(table).map(|table| table.fields.iter());
        let mut fields = fields.into_iter().flatten();
        let renamed = fields.find(|(_, now)| now.was.as_ref() == Some(field));
        renamed.map_or(field, |(name, _)| name)
    }

    /// The fields of this table that have another name now: the old one and the new one.
    pub fn renamed(&self, table: &Word) -> Vec<(&'a Word, &'a Word)> {
        let old = self.old.table(table).map(|table| table.fields.keys());
        let names = old.into_iter().flatten();
        let names = names.map(|name| (name, self.name_now(table, name)));
        names.filter(|(old, new)| old != new).collect()
    }

    /// The fields that this table didn't have. All of a new table.
    pub fn added(&self, table: &Word) -> Vec<&'a Word> {
        let old = self.old.table(table);
        let was_there = |name: &Word, was: Option<&Word>| {
            old.is_some_and(|old| old.fields.contains_key(was.unwrap_or(name)))
        };
        let new = self.new.table(table).map(|table| table.fields.iter());
        let new = new.into_iter().flatten();
        let new = new.filter(|(name, field)| !was_there(name, field.was.as_ref()));
        new.map(|(name, _)| name).collect()
    }

    /// What a save of an old version doesn't say, because its contract has no such field. `check` lets only such fields
    /// through that may be empty.
    pub fn unsaid(&self, operation: &OperationName) -> Vec<&'a Word> {
        let old = self.old.writes.get(operation);
        let Some((old, new)) = old.zip(self.new.writes.get(operation)) else {
            return Vec::new();
        };
        let said = old.input.iter();
        let said: Vec<_> = said.map(|field| self.name_now(&old.table, field)).collect();
        let new = new.input.iter();
        new.filter(|field| !said.contains(field)).collect()
    }

    fn check(&self) -> Checked {
        let (old, new) = (self.old, self.new);
        rule(
            old.app == new.app,
            "app",
            "it is the contract of another app",
        )?;
        rule(
            new.number > old.number,
            "contract",
            "its number is not higher than the one before",
        )?;
        for (name, table) in &old.tables {
            self.check_table(name, table)?;
        }
        for (name, table) in &new.tables {
            let is_new = !old.tables.contains_key(name);
            let names_one = table.fields.values().any(|field| field.was.is_some());
            rule(
                !(is_new && names_one),
                name,
                "a field of a new table had no name before",
            )?;
        }
        self.check_scope(&old.scope, &new.scope)?;
        let people = Word::new(PEOPLE).or_else(|_| no("people", "it is no name"))?;
        let has_all = |table: &Word, old: &'a [Word], new: &[Word]| {
            let mut old = old.iter();
            old.all(|field| new.contains(self.name_now(table, field)))
        };
        let groups = old.groups().map_or(&people, |groups| groups);
        rule(
            has_all(&people, &old.me.person, &new.me.person)
                && has_all(groups, &old.me.group, &new.me.group),
            "me",
            "it shows less than before",
        )?;
        for (name, list) in &old.reads {
            self.check_list(name, list)?;
        }
        for (name, write) in &old.writes {
            self.check_write(name, write)?;
        }
        Ok(())
    }

    fn check_table(&self, name: &Word, old: &'a Table) -> Checked {
        let Some(new) = self.new.table(name) else {
            return no(name, "this table is gone");
        };
        rule(new.id == old.id, name, "its id has another type")?;
        for (field, now) in &new.fields {
            let place = format!("{name}.{field}");
            match &now.was {
                Some(was) => {
                    let is_there = old.fields.contains_key(was);
                    rule(is_there, &place, "`was` names no field from before")?;
                    // Two names could change places, and no version would know which value it gets.
                    let is_free = !old.fields.contains_key(field) && !new.fields.contains_key(was);
                    rule(is_free, &place, "a name from before has another meaning")?;
                    // The second one would get no column.
                    let is_only = self.name_now(name, was) == field;
                    rule(is_only, &place, "another field has the same `was`")?;
                }
                None if old.fields.contains_key(field) => {}
                // The rows that are there have nothing in it, and old versions don't name it.
                None => rule(now.optional, &place, "a new field is not optional")?,
            }
        }
        for (field, before) in &old.fields {
            let name_now = self.name_now(name, field);
            let Some(now) = new.fields.get(name_now) else {
                return no(format!("{name}.{field}"), "this field is gone");
            };
            rule(
                (&now.kind, now.optional) == (&before.kind, before.optional),
                format!("{name}.{name_now}"),
                "it has another type than before",
            )?;
        }
        let unique = old.unique.iter().map(|together| {
            let names = together.iter().map(|field| self.name_now(name, field));
            names.cloned().collect::<Vec<_>>()
        });
        rule(
            unique.eq(new.unique.iter().cloned()),
            name,
            "`unique` is not as before",
        )
    }

    fn check_scope(&self, old: &'a Scope, new: &Scope) -> Checked {
        let now = |field| self.name_now(&old.table, field);
        let is_the_same = (
            &old.table,
            now(&old.person),
            now(&old.group),
            now(&old.role),
        ) == (&new.table, &new.person, &new.group, &new.role);
        rule(is_the_same, "scope", "it is not as before")
    }

    fn check_list(&self, name: &OperationName, old: &'a List) -> Checked {
        let Some(new) = self.new.reads.get(name) else {
            return no(name, "this read is gone");
        };
        rule(new.from == old.from, name, "it is about another table")?;
        let now = |field| self.name_now(&old.from, field);
        let shows = old.show.iter().all(|field| new.show.contains(now(field)));
        let with = old.with.iter().all(|(field, shown)| {
            let to = self.leads_to(&old.from, field);
            let new = new.with.get(now(field));
            to.zip(new).is_some_and(|(to, new)| {
                let mut shown = shown.iter();
                shown.all(|field| new.contains(self.name_now(to, field)))
            })
        });
        rule(shows && with, name, "it shows less than before")?;
        let filters = old.filters.iter();
        let mut filters = filters.map(|field| new.filters.contains(now(field)));
        rule(filters.all(|is_there| is_there), name, "a filter is gone")?;
        // An old version doesn't know that a row can be missing.
        let is_whole = old.too_long == TooLong::Newest || new.too_long == TooLong::Refuse;
        rule(is_whole, name, "it can be cut now, and it could not before")
    }

    fn check_write(&self, name: &OperationName, old: &'a Write) -> Checked {
        let Some(new) = self.new.writes.get(name) else {
            return no(name, "this save is gone");
        };
        let now = |field| self.name_now(&old.table, field);
        let is_the_same = match (&old.does, &new.does) {
            (Does::Insert, Does::Insert) => true,
            (Does::Update { saw: old }, Does::Update { saw: new }) => {
                old.as_ref().map(now) == new.as_ref()
            }
            _ => false,
        };
        rule(
            is_the_same && new.table == old.table,
            name,
            "it does something else than before",
        )?;
        let keeps = old.input.iter().all(|field| new.input.contains(now(field)));
        rule(keeps, name, "a field of `input` is gone")?;
        let unsaid = self.unsaid(name);
        rule(
            unsaid.is_empty() || old.does == Does::Insert,
            name,
            "an old version would empty the new field in `input`, because it doesn't know it",
        )?;
        let added = self.added(&old.table);
        rule(
            unsaid.iter().all(|field| added.contains(field)),
            name,
            "an old version doesn't say what `input` has now",
        )
    }

    fn leads_to(&self, table: &Word, field: &Word) -> Option<&'a Word> {
        self.old.table(table)?.fields.get(field)?.kind.leads_to()
    }

    /// These values under the names of the new contract. `id` and `from` are the same in each.
    fn up(&self, table: &Word, values: Row) -> Row {
        let old = self.old.table(table);
        let values = values.into_iter().map(|(name, value)| {
            let mut fields = old.into_iter().flat_map(|table| table.fields.keys());
            let field = fields.find(|field| field.as_str() == name);
            let now = field.map(|field| self.name_now(table, field).as_str().to_owned());
            (now.unwrap_or(name), value)
        });
        values.collect()
    }

    fn read(&self, read: AppRead) -> AppRead {
        match read {
            AppRead::List(asked) => AppRead::List(match self.old.list(&asked) {
                Some(list) => Asked {
                    values: self.up(&list.from, asked.values),
                    operation: asked.operation,
                },
                None => asked,
            }),
            AppRead::Me | AppRead::Extra(_) => read,
        }
    }

    fn write(&self, write: AppWrite) -> AppWrite {
        match write {
            AppWrite::Change(asked) => {
                let Some(old) = self.old.write(&asked) else {
                    return AppWrite::Change(asked);
                };
                let mut values = self.up(&old.table, asked.values);
                let unsaid = self.unsaid(&asked.operation).into_iter();
                values.extend(unsaid.map(|field| (field.as_str().to_owned(), Value::Null)));
                AppWrite::Change(Asked {
                    operation: asked.operation,
                    values,
                })
            }
            AppWrite::PutExtra(..) | AppWrite::DeleteExtra(_) => write,
        }
    }

    /// Only `id` and these fields of a row of the new contract, under their old names.
    fn down(&self, table: &Word, row: &Row, fields: impl Iterator<Item = &'a Word>) -> Row {
        let value = |name: &str| row.get(name).cloned().unwrap_or_default();
        let fields = fields.map(|field| {
            let now = self.name_now(table, field);
            (field.as_str().to_owned(), value(now.as_str()))
        });
        let id = (ID.to_owned(), value(ID));
        fields.chain([id]).collect()
    }

    fn read_answer(&self, read: &AppRead, mut answer: Value) -> Value {
        match read {
            AppRead::Me => {
                let people = Word::new(PEOPLE).ok();
                let me = &self.old.me;
                if let (Some(people), Some(Value::Object(row))) =
                    (&people, answer.get_mut("person"))
                {
                    *row = self.down(people, row, me.person.iter());
                }
                let groups = answer.get_mut("groups").and_then(Value::as_array_mut);
                for group in groups.into_iter().flatten() {
                    if let (Some(table), Value::Object(row)) = (self.old.groups(), group) {
                        let role = row.get("role").cloned().unwrap_or_default();
                        *row = self.down(table, row, me.group.iter());
                        row.insert("role".to_owned(), role);
                    }
                }
                answer
            }
            AppRead::List(asked) => {
                let items = answer.get_mut("items").and_then(Value::as_array_mut);
                if let (Some(list), Some(items)) = (self.old.list(asked), items) {
                    for item in items {
                        if let Value::Object(row) = item {
                            *row = self.item(list, row);
                        }
                    }
                }
                answer
            }
            AppRead::Extra(_) => answer,
        }
    }

    /// One row of a list. Where the new contract shows more of the row that a `ref` names, the old one still gets what
    /// it knows: fewer fields, or only the id.
    fn item(&self, list: &'a List, row: &Row) -> Row {
        let mut item = self.down(&list.from, row, list.show.iter());
        for field in &list.show {
            let Some(Value::Object(other)) = item.get(field.as_str()) else {
                continue;
            };
            let to = self.leads_to(&list.from, field);
            let shown = match (list.with.get(field), to) {
                (Some(shown), Some(to)) => Value::Object(self.down(to, other, shown.iter())),
                _ => other.get(ID).cloned().unwrap_or_default(),
            };
            item.insert(field.as_str().to_owned(), shown);
        }
        item
    }

    fn saved_answer(&self, write: &AppWrite, answer: Value) -> Value {
        let table = match write {
            AppWrite::Change(asked) => self.old.write(asked).map(|write| &write.table),
            AppWrite::PutExtra(..) | AppWrite::DeleteExtra(_) => None,
        };
        let fields = table.and_then(|name| Some((name, self.old.table(name)?.fields.keys())));
        match (fields, answer) {
            (Some((table, fields)), Value::Object(row)) => {
                Value::Object(self.down(table, &row, fields))
            }
            (_, answer) => answer,
        }
    }

    /// The rows of this table as the change of the database leaves them.
    pub fn rows(&self, table: &Word, rows: &[Row]) -> Vec<Row> {
        let added = self.added(table);
        let rows = rows.iter().map(|row| {
            let mut row = self.up(table, row.clone());
            let added = added.iter();
            row.extend(added.map(|field| (field.as_str().to_owned(), Value::Null)));
            row
        });
        rows.collect()
    }

    /// The same for all data of a package.
    pub fn data(&self, data: &Data) -> Data {
        let tables = self.new.tables.keys().map(|table| {
            let rows = self.rows(table, data.rows(table.as_str()));
            (table.clone(), rows)
        });
        data.with_tables(tables.collect::<BTreeMap<_, _>>())
    }
}
