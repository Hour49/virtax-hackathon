//! The rows of an app package in memory. What is allowed and what changes comes from the same code as in the real store
//! (`yours_core::app`). How rows are found, filtered and kept is written a second time here, without SQL.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use yours_core::access::Refusal;
use yours_core::app::{
    Asked, Contract, Contracts, Data, Facts, New, NotDone, PEOPLE, Plan, Roles, Row, Save, Way,
    Word,
};
use yours_core::formats::class_app_v1::SENDER_SECONDS;
use yours_core::formats::release::{ContractName, Migration};
use yours_core::ids::{Hash, PersonId};
use yours_core::ports::live::{DataError, StoreError};
use yours_core::time::{TextTime, Time};

const REFUSED: DataError = DataError::Refused(Refusal::AppRule);

#[derive(Debug, Clone)]
pub struct AppRows {
    contracts: Contracts,
    /// Which of them the tables have.
    place: usize,
    contract: Arc<Contract>,
    tables: BTreeMap<Word, Vec<Row>>,
}

fn id(row: &Row) -> Option<&Value> {
    row.get("id")
}

/// Numbers by their size and words by their letters. One table never has both.
fn place(row: &Row) -> (u64, String) {
    let number = id(row).and_then(Value::as_u64).unwrap_or_default();
    let word = id(row).and_then(Value::as_str).unwrap_or_default();
    (number, word.to_owned())
}

fn why_not(not_done: NotDone) -> DataError {
    match not_done {
        NotDone::AgainstTheRules => REFUSED,
        NotDone::Changed => DataError::Changed,
    }
}

impl AppRows {
    pub fn new(contracts: Contracts, data: &Data) -> Self {
        let contract = contracts.first().clone();
        let tables = contract.tables.keys();
        let tables = tables.map(|table| (table.clone(), data.rows(table.as_str()).to_vec()));
        Self {
            tables: tables.collect(),
            place: 0,
            contracts,
            contract,
        }
    }

    pub fn way(&self, asked: &ContractName) -> Result<Way<'_>, Refusal> {
        let way = self.contracts.way(asked, self.place);
        way.ok_or(Refusal::OperationNotAllowed)
    }

    /// To the next contract, if the migration names it.
    pub fn migrate(&mut self, migration: &Migration) -> Result<(), StoreError> {
        let next = self.contracts.steps().nth(self.place);
        let next = next.filter(|step| step.new.hash() == migration.sha256);
        let step = next.ok_or_else(|| StoreError::Refused {
            why: "it is not the contract after the one of these tables".to_owned(),
        })?;
        let tables = step.new.tables.keys().map(|table| {
            let rows = self.tables.get(table).map(Vec::as_slice);
            (table.clone(), step.rows(table, rows.unwrap_or_default()))
        });
        let (tables, contract) = (tables.collect(), Arc::new(step.new.clone()));
        (self.tables, self.contract, self.place) = (tables, contract, self.place + 1);
        Ok(())
    }

    pub fn contract_hash(&self) -> Hash {
        self.contract.hash()
    }

    fn rows(&self, table: &str) -> &[Row] {
        let mut tables = self.tables.iter();
        let found = tables.find(|(name, _)| name.as_str() == table);
        found.map_or(&[], |(_, rows)| rows)
    }

    fn row(&self, table: &str, wanted: &Value) -> Option<&Row> {
        let mut rows = self.rows(table).iter();
        rows.find(|row| id(row) == Some(wanted))
    }

    fn roles(&self) -> Roles {
        let scope = &self.contract.scope;
        Roles::of(scope, self.rows(scope.table.as_str()))
    }

    pub fn roles_of(&self, person: &PersonId) -> Option<BTreeSet<String>> {
        self.row(PEOPLE, &person.as_str().into())?;
        Some(self.roles().words(person.as_str()))
    }

    pub fn names(&self) -> BTreeMap<PersonId, String> {
        let names = self.rows(PEOPLE).iter().filter_map(|row| {
            let id = PersonId::new(id(row)?.as_str()?).ok()?;
            Some((id, row.get("name")?.as_str()?.to_owned()))
        });
        names.collect()
    }

    pub fn me(&self, person: &PersonId, now: Time) -> Result<Value, Refusal> {
        let own = self.row(PEOPLE, &person.as_str().into());
        let own = own.ok_or(Refusal::AppRule)?;
        let groups = self.contract.groups().ok_or(Refusal::AppRule)?;
        let groups = self.rows(groups.as_str());
        Ok(self.contract.me(own, groups, &self.roles(), now))
    }

    pub fn list(&self, person: &PersonId, asked: &Asked) -> Result<Value, Refusal> {
        let list = self.contract.list(asked);
        let list = list.ok_or(Refusal::OperationNotAllowed)?;
        let reach = list.reach(person, &self.roles());
        let fits = |row: &&Row| {
            let mut wanted = asked.values().iter();
            wanted.all(|(field, value)| row.get(field) == Some(value))
        };
        let rows = self.rows(list.from.as_str()).iter();
        let seen = rows.filter(|row| reach.iter().any(|reach| reach.has(row)));
        let mut seen: Vec<Row> = seen.filter(fits).cloned().collect();
        seen.sort_by_key(|row| std::cmp::Reverse(place(row)));
        let kept = list.cut(&self.contract, seen);
        let kept = kept.map_err(|_| Refusal::AppRule)?;
        let others = list.looks_up(&self.contract, &kept).into_iter();
        let others = others.map(|(field, table, _)| (field, self.rows(table.as_str()).to_vec()));
        Ok(list.answer(&kept, &others.collect()))
    }

    pub fn allowed(&self, person: &PersonId, asked: &Asked, now: Time) -> Result<Facts, Refusal> {
        let write = self.contract.write(asked);
        let write = write.ok_or(Refusal::OperationNotAllowed)?;
        let needs = self.contract.needs(write, asked, person);
        let row = needs.row.as_ref();
        let refs = needs.refs.iter().filter_map(|(field, table, id)| {
            let row = self.row(table.as_str(), id)?;
            Some((field.clone(), row.clone()))
        });
        let facts = Facts {
            row: row.and_then(|(table, id)| self.row(table.as_str(), id).cloned()),
            refs: refs.collect(),
            roles: self.roles(),
        };
        let save = Save {
            asked,
            facts: &facts,
            person,
            now,
        };
        if needs.are_met(&facts) && write.is_allowed(save) {
            Ok(facts)
        } else {
            Err(Refusal::AppRule)
        }
    }

    /// Whoever calls it throws everything away if it fails.
    pub fn change(
        &mut self,
        person: &PersonId,
        asked: &Asked,
        facts: &Facts,
        now: Time,
    ) -> Result<Value, DataError> {
        let contract = self.contract.clone();
        let write = contract.write(asked).ok_or(REFUSED)?;
        let save = Save {
            asked,
            facts,
            person,
            now,
        };
        let plan = write.plan(&contract, save);
        let plan = plan.map_err(why_not)?;
        let row = match plan {
            Plan::Insert(new) => self.insert(person, new, now)?,
            Plan::Update {
                table,
                id: its,
                fields,
            } => {
                let rows = self.tables.get_mut(&table).ok_or(REFUSED)?;
                let row = rows.iter_mut().find(|row| id(row) == Some(&its));
                let row = row.ok_or(REFUSED)?;
                row.extend(fields);
                row.clone()
            }
        };
        let also = write.also(&contract, save, &row);
        if let Some(also) = also.map_err(why_not)? {
            self.insert(person, also, now)?;
        }
        Ok(Value::Object(row))
    }

    fn insert(&mut self, person: &PersonId, new: New, now: Time) -> Result<Row, DataError> {
        if !new.has_room(self.made_lately(person, &new, now)) {
            return Err(REFUSED);
        }
        let New { table, mut row, .. } = new;
        let unique = &self.contract.table(&table).ok_or(REFUSED)?.unique;
        let rows = self.tables.entry(table).or_default();
        let is_the_same = |other: &Row| {
            let mut unique = unique.iter();
            unique.any(|fields| {
                let mut fields = fields.iter().map(Word::as_str);
                fields.all(|field| other.get(field) == row.get(field))
            })
        };
        if rows.iter().any(is_the_same) {
            return Err(REFUSED);
        }
        let last = rows
            .iter()
            .map(|row| place(row).0)
            .max()
            .unwrap_or_default();
        row.insert("id".to_owned(), (last + 1).into());
        rows.push(row.clone());
        Ok(row)
    }

    fn made_lately(&self, person: &PersonId, new: &New, now: Time) -> (usize, usize) {
        let (table, by, at) = (&new.table, &new.made_by, &new.made_at);
        let is_lately = |row: &&Row| {
            let at = row.get(at.as_str()).and_then(Value::as_str);
            let at = at.and_then(|at| TextTime::try_from(at.to_owned()).ok());
            at.is_some_and(|at| at.0 <= now && now.since(at.0) < SENDER_SECONDS)
        };
        let rows = self.rows(table.as_str()).iter();
        let theirs = rows.filter(|row| row.get(by.as_str()) == Some(&person.as_str().into()));
        let theirs = theirs.filter(is_lately);
        let sizes = theirs.map(|row| {
            let fields = row.keys().map(String::as_str);
            self.contract.size(table, fields, row)
        });
        sizes.fold((0, 0), |(rows, text), size| (rows + 1, text + size))
    }
}
