//! The folder of an app that isn't the class app (spec 10, "What a package is"), read once at the start. A file that is
//! missing or doesn't fit ends the start with its name.

use super::{WiringError, not_connected};
use crate::frame::TestPerson;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use yours_adapter_postgres::app::AppSeed;
use yours_checks::run::Runner as CheckRunner;
use yours_core::access::Role;
use yours_core::app::{Contract, Data, PEOPLE, Roles, Row};
use yours_core::ids::PersonId;
use yours_core::ports::app_store::AppStore;
use yours_core::ports::versions::Observations;
use yours_core::time::Time;
use yours_wishes::build::{Package, Somebody};

/// The fields in which people write what something is called. No name in a check may be one of these texts.
const TITLES: [&str; 2] = ["name", "title"];

/// It fits together: the data have the tables of the contract, and each person is somebody in it.
#[derive(Debug, Clone)]
pub struct AppPackage {
    pub contract: Arc<Contract>,
    pub data: Arc<Data>,
    /// The files as they are, for the questions to the AI.
    pub contract_text: String,
    data_text: String,
    /// `names.json`: what the app calls things before any wish.
    pub names: String,
    about: String,
}

/// The app of a package, and the store that has its data. It is the same store as the one in `Ports::live`.
#[derive(Clone)]
pub struct Hosted {
    pub package: Arc<AppPackage>,
    pub store: Arc<dyn AppStore>,
}

fn text(row: &Row, field: &str) -> Option<String> {
    row.get(field).and_then(Value::as_str).map(str::to_owned)
}

impl AppPackage {
    pub fn read(folder: &Path) -> Result<Self, WiringError> {
        let failed = |name: &str, why: String| WiringError::Package {
            file: folder.join(name),
            why,
        };
        let file = |name: &str| {
            let read = fs::read_to_string(folder.join(name));
            read.map_err(|error| failed(name, error.to_string()))
        };
        let (contract_text, data_text) = (file("contract.json")?, file("data.json")?);
        let contract = Contract::read(&contract_text)
            .map_err(|error| failed("contract.json", error.to_string()))?;
        let data = Data::read(&data_text, &contract)
            .map_err(|error| failed("data.json", error.to_string()))?;
        Ok(Self {
            contract: Arc::new(contract),
            data: Arc::new(data),
            contract_text,
            data_text,
            names: file("names.json")?,
            about: file("about.md")?,
        })
    }

    /// The time of its test worlds.
    pub fn now(&self) -> Time {
        self.data.now
    }

    /// What a new database begins with, the live one and those of test worlds alike.
    pub(super) fn seed(&self) -> AppSeed {
        AppSeed {
            contract: self.contract.clone(),
            data: self.data.clone(),
        }
    }

    /// Everybody in the order of the file, with their groups.
    pub fn people(&self) -> Vec<TestPerson> {
        let scope = &self.contract.scope;
        let roles = Roles::of(scope, self.data.rows(scope.table.as_str()));
        let people = self.data.people().map(|(id, row)| TestPerson {
            name: text(row, "name").unwrap_or_else(|| id.to_string()),
            role: Role::of(&roles.words(id.as_str())),
            about: self.groups(&roles, &id),
            id,
        });
        people.collect()
    }

    /// "Programme", or "Programme (admin), Volunteers (guest)" for somebody in several groups.
    fn groups(&self, roles: &Roles, person: &PersonId) -> Option<String> {
        let table = self.contract.groups()?;
        let theirs: Vec<_> = roles.all(person.as_str()).collect();
        let named = theirs.iter().map(|(group, role)| {
            let mut rows = self.data.rows(table.as_str()).iter();
            let row = rows.find(|row| text(row, "id").as_deref() == Some(*group));
            let name = row.and_then(|row| text(row, "name"));
            let name = name.unwrap_or_else(|| (*group).to_owned());
            match theirs.len() {
                1 => name,
                _ => format!("{name} ({role})"),
            }
        });
        let named: Vec<_> = named.collect();
        (!named.is_empty()).then(|| named.join(", "))
    }

    /// For the builder.
    pub(super) fn for_questions(&self) -> Package {
        let people = self.people().into_iter().map(|one| Somebody {
            id: one.id,
            name: one.name,
            role: one.role,
        });
        let tables = self.contract.tables.keys().map(|table| table.as_str());
        let rows = tables
            .filter(|table| *table != PEOPLE)
            .flat_map(|table| self.data.rows(table));
        let titles = rows.flat_map(|row| TITLES.iter().filter_map(|field| text(row, field)));
        Package {
            about: self.about.clone(),
            contract: self.contract_text.clone(),
            data: self.data_text.clone(),
            names: self.names.clone(),
            people: people.collect(),
            titles: titles.collect(),
        }
    }
}

/// The one that knows the names and the people of this app. `None`: the class app.
pub(super) fn check_runner(
    package: Option<&AppPackage>,
    observations: Arc<dyn Observations>,
) -> Result<CheckRunner, WiringError> {
    let runner = match package {
        None => CheckRunner::new(observations),
        Some(package) => {
            let people = package.data.people().map(|(id, _)| id);
            CheckRunner::of(&package.names, people, observations)
        }
    };
    runner.map_err(|error| not_connected("the check runner")(&error))
}
