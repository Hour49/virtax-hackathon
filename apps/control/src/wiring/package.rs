//! The folder of an app that isn't the class app (spec 10, "What a package is"), read once at the start, and one more for
//! each next contract. A file that is missing or doesn't fit ends the start with its name.

use super::{WiringError, not_connected};
use crate::frame::TestPerson;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use yours_adapter_postgres::app::AppSeed;
use yours_checks::run::Runner as CheckRunner;
use yours_core::access::Role;
use yours_core::app::{Contract, Contracts, Data, Roles, Row};
use yours_core::formats::release::{ContractVersion, Migration, RenamedOperation};
use yours_core::ids::{PersonId, ReleaseId};
use yours_core::ports::app_store::AppStore;
use yours_core::ports::live::ReleaseState;
use yours_core::ports::updates::{ReleaseError, Releases};
use yours_core::ports::versions::Observations;
use yours_core::serves::World;
use yours_core::text::Invalid;
use yours_core::time::Time;
use yours_wishes::build::Package;

/// It fits together: the data have the tables of the first contract, each person is somebody in it, and each contract
/// follows the one before it.
#[derive(Debug, Clone)]
pub struct AppPackage {
    pub contracts: Contracts,
    /// In the words of the first contract, as every new database begins.
    pub data: Arc<Data>,
    /// What the first folder says, and then those of the next contracts.
    first: Said,
    later: Vec<Said>,
}

/// What a folder says beside its contract.
#[derive(Debug, Clone)]
struct Said {
    contract: Arc<Contract>,
    /// In the words of this contract.
    data: Arc<Data>,
    /// `data.json` as it is. In a next contract, the same rows after the change.
    data_text: String,
    /// `names.json`: what the app calls things before any wish.
    names: String,
    about: String,
}

/// One folder of the setting, whose files are read by name.
struct Folder<'a>(&'a Path);

impl Folder<'_> {
    fn failed(&self, name: &str, why: impl ToString) -> WiringError {
        WiringError::Package {
            file: self.0.join(name),
            why: why.to_string(),
        }
    }

    fn file(&self, name: &str) -> Result<String, WiringError> {
        let read = fs::read_to_string(self.0.join(name));
        read.map_err(|error| self.failed(name, error))
    }

    fn contract(&self) -> Result<Arc<Contract>, WiringError> {
        let contract = Contract::read(&self.file("contract.json")?);
        contract
            .map(Arc::new)
            .map_err(|error| self.failed("contract.json", error))
    }

    fn said(
        &self,
        contract: Arc<Contract>,
        data: Arc<Data>,
        data_text: String,
    ) -> Result<Said, WiringError> {
        Ok(Said {
            contract,
            data,
            data_text,
            names: self.file("names.json")?,
            about: self.file("about.md")?,
        })
    }
}

/// The app of a package, and the store that has its data. It is the same store as the one in `Ports::live`.
#[derive(Clone)]
pub struct Hosted {
    pub package: Arc<AppPackage>,
    pub store: Arc<dyn AppStore>,
}

impl Hosted {
    /// The live database has the tables of one contract. If its file isn't there any more, the start ends here.
    pub async fn fits_its_database(&self) -> Result<(), WiringError> {
        let made_for = self.store.made_for(&World::Live).await;
        let made_for = made_for.map_err(|error| not_connected("the live database")(&error))?;
        let place = self.package.contracts.place(&made_for);
        place.map(drop).ok_or(WiringError::OtherContract)
    }

    /// Only the first release may be missing in the folder of the releases, because its image can come from the settings.
    /// Whoever misses it takes it for one with the first contract. If the live tables have a later one, that would be wrong.
    /// Not in the middle of an update: the tables change before the release does.
    pub async fn knows_the_live_release(
        &self,
        state: &dyn ReleaseState,
        releases: &dyn Releases,
    ) -> Result<(), WiringError> {
        let failed = not_connected("the live database");
        let made_for = self.store.made_for(&World::Live).await;
        let made_for = made_for.map_err(|error| failed(&error))?;
        if self.package.contracts.place(&made_for) == Some(0) {
            return Ok(());
        }
        let live = state.live(&World::Live).await;
        let release = live.map_err(|error| failed(&error))?.release;
        match releases.release(&release).await {
            Err(ReleaseError::Missing) => Err(WiringError::ReleaseGone { release }),
            // Whoever needs it says what is wrong with it.
            Ok(_) | Err(ReleaseError::Damaged { .. } | ReleaseError::Failed { .. }) => Ok(()),
        }
    }
}

fn text(row: &Row, field: &str) -> Option<String> {
    row.get(field).and_then(Value::as_str).map(str::to_owned)
}

impl AppPackage {
    pub fn read(folder: &Path) -> Result<Self, WiringError> {
        let folder = Folder(folder);
        let (contract, data_text) = (folder.contract()?, folder.file("data.json")?);
        let data = Data::read(&data_text, &contract);
        let data = Arc::new(data.map_err(|error| folder.failed("data.json", error))?);
        let said = folder.said(contract.clone(), data.clone(), data_text)?;
        Ok(Self {
            contracts: contract.into(),
            data,
            first: said,
            later: Vec::new(),
        })
    }

    /// Adds the folder with the next contract. It has no `data.json`: the rows are those of the first one, after the
    /// change.
    pub fn and_then(self, folder: &Path) -> Result<Self, WiringError> {
        let folder = Folder(folder);
        let contract = folder.contract()?;
        let contracts = self.contracts.and_then(contract.clone());
        let contracts = contracts.map_err(|error| folder.failed("contract.json", error))?;
        let mut later = self.later;
        let steps = contracts.steps();
        let data = steps.fold((*self.data).clone(), |data, step| step.data(&data));
        let text = data.text();
        later.push(folder.said(contract, Arc::new(data), text)?);
        Ok(Self {
            contracts,
            first: self.first,
            later,
            data: self.data,
        })
    }

    /// The folders of the setting `package`, the oldest contract first. `None`: there is none, so it is the class app.
    pub fn read_all(folders: &[PathBuf]) -> Result<Option<Self>, WiringError> {
        let Some((first, later)) = folders.split_first() else {
            return Ok(None);
        };
        let first = Self::read(first)?;
        let all = later
            .iter()
            .try_fold(first, |package, next| package.and_then(next));
        all.map(Some)
    }

    /// The time of its test worlds.
    pub fn now(&self) -> Time {
        self.data.now
    }

    /// What a new database begins with, the live one and those of test worlds alike. `migrations` are what the releases
    /// up to its own have changed (`changes_up_to`).
    pub(super) fn seed(&self, migrations: Vec<Migration>) -> AppSeed {
        AppSeed {
            contracts: self.contracts.clone(),
            data: self.data.clone(),
            migrations,
        }
    }

    /// The changes of the tables from the first contract to the one of this release, the oldest first.
    pub(super) async fn changes_up_to(
        &self,
        release: &ReleaseId,
        releases: &dyn Releases,
    ) -> Result<Vec<Migration>, ReleaseError> {
        // The image of a first release can come from the settings, and nobody has written it down then. It has the first contract.
        if self.contracts.steps().next().is_none() {
            return Ok(Vec::new());
        }
        let first = self.contracts.first().number;
        let mut changes = Vec::new();
        let mut next = Some(release.clone());
        while let Some(id) = next {
            let release = match releases.release(&id).await {
                Err(ReleaseError::Missing) => break,
                release => release?,
            };
            if release.contract == first {
                break;
            }
            changes.splice(0..0, release.migrations);
            next = release.previous;
        }
        Ok(changes)
    }

    /// What the app before a release with this contract calls things.
    pub(super) fn names_before(&self, contract: ContractVersion) -> &str {
        let before = self.said().filter(|said| said.contract.number < contract);
        &before.last().unwrap_or(&self.first).names
    }

    /// What the app of this contract calls things. `None`: that of the first one.
    pub(super) fn names_of(&self, contract: Option<ContractVersion>) -> &str {
        let its = self
            .said()
            .filter(|said| Some(said.contract.number) <= contract);
        &its.last().unwrap_or(&self.first).names
    }

    fn said(&self) -> impl Iterator<Item = &Said> {
        std::iter::once(&self.first).chain(&self.later)
    }

    /// The operations whose fields have other names in the contract with this number than in an older one. The owner
    /// said it in the contract, with `was`, so no release has to say it again.
    pub(super) fn renames_to(
        &self,
        contract: ContractVersion,
    ) -> Result<Vec<RenamedOperation>, Invalid> {
        self.contracts.renames_to(contract)
    }

    /// Everybody in the order of the file, with their groups.
    pub fn people(&self) -> Vec<TestPerson> {
        let scope = &self.contracts.first().scope;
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
        let contract = self.contracts.first().clone();
        let table = contract.groups()?;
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

    /// For the builder: the first contract, and the next ones.
    pub(super) fn for_questions(&self) -> (Package, Vec<Package>) {
        let questions = |said: &Said| {
            let texts = [said.contract.text(), &said.data_text, &said.names];
            let texts = texts.map(str::to_owned);
            Package::new(said.about.clone(), texts, &said.contract, &said.data)
        };
        let next = self.later.iter().map(questions);
        (questions(&self.first), next.collect())
    }

    /// What some release of the app calls things.
    fn all_names(&self) -> impl Iterator<Item = &str> {
        self.said().map(|said| said.names.as_str())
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
            CheckRunner::of(package.all_names(), people, observations)
        }
    };
    runner.map_err(|error| not_connected("the check runner")(&error))
}
