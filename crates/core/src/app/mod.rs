//! An app that isn't the class app: what its owner says about its data, and what follows from it for each request
//! (spec 10). Nothing here reads or writes: a store brings the rows, and does what a `Plan` says.

mod ask;
mod chain;
mod check;
mod contract;
mod data;
mod field;
mod list;
mod plan;

pub use ask::{AppRead, AppWrite, Asked, NotInContract};
pub use chain::{Contracts, Step, Way};
pub use check::BadContract;
pub use contract::{
    Also, AppWord, Contract, Does, List, Me, Must, Right, Scope, Source, Table, TooLong, Word,
    Write,
};
pub use data::{BadData, Data};
pub use field::{Field, IdKind, Kind};
pub use list::Reach;
pub use list::TooManyRows;
pub use plan::{Facts, Needs, New, NotDone, Plan, Save, who_and_when};

use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A row with its `id`, under the names of the contract.
pub type Row = Map<String, Value>;

/// The table of the people. Every app has it.
pub const PEOPLE: &str = "people";
pub const ID: &str = "id";

/// Which role people have in which group: person, group, role.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roles(BTreeMap<String, BTreeMap<String, String>>);

impl Roles {
    /// From the rows of the table that `scope` names. A row that isn't whole gives nobody a role.
    pub fn of(scope: &Scope, rows: &[Row]) -> Self {
        let mut roles = Self::default();
        for row in rows {
            let text = |field: &Word| row.get(field.as_str())?.as_str().map(str::to_owned);
            let whole = (text(&scope.person), text(&scope.group), text(&scope.role));
            if let (Some(person), Some(group), Some(role)) = whole {
                roles.0.entry(person).or_default().insert(group, role);
            }
        }
        roles
    }

    pub fn is(&self, person: &str, group: &Value, any_of: &BTreeSet<String>) -> bool {
        let group = group.as_str();
        let role = group.and_then(|group| self.0.get(person)?.get(group));
        role.is_some_and(|role| any_of.contains(role))
    }

    /// The groups in which this person has one of these roles.
    pub fn groups(&self, person: &str, any_of: &BTreeSet<String>) -> Vec<String> {
        let theirs = self.0.get(person).into_iter().flatten();
        let fitting = theirs.filter(|(_, role)| any_of.contains(*role));
        fitting.map(|(group, _)| group.clone()).collect()
    }

    /// All groups of this person with their role.
    pub fn all(&self, person: &str) -> impl Iterator<Item = (&str, &str)> {
        let theirs = self.0.get(person).into_iter().flatten();
        theirs.map(|(group, role)| (group.as_str(), role.as_str()))
    }

    /// What this person is, over all their groups.
    pub fn words(&self, person: &str) -> BTreeSet<String> {
        self.all(person).map(|(_, role)| role.to_owned()).collect()
    }
}
