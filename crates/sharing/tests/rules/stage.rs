//! Three wishes that the owner named as alike. The one of Ana was picked, passed the factory, and waits for the
//! owner. Olga and Otto own the app, and have nothing to do with these wishes.

use std::collections::BTreeSet;
use yours_core::access::PersonAccess;
use yours_core::ids::{BuildHash, Hash, PersonId};
use yours_core::serves::AppVersion;
use yours_core::sharing::{FactoryPart, FactoryReport, NamedWish, Outcome, SharedWish};
use yours_core::version::{Approval, Sharing, VersionRecord};
use yours_sharing::approval::{Click, Facts, NotApproved, approve};
use yours_testkit::build::{at, built, family, person, version, wish};

pub const ALL_STATES: [Sharing; 7] = [
    Sharing::Private,
    Sharing::Candidate,
    Sharing::InFactory,
    Sharing::FactoryFailed,
    Sharing::WaitingForOwner,
    Sharing::OwnerRefused,
    Sharing::Shared,
];

pub fn hash(text: &str) -> BuildHash {
    BuildHash(Hash::of(text.as_bytes()))
}

/// The accepted wish of this person, with a family of its own.
pub fn wish_of(id: &str, author: &str) -> VersionRecord {
    VersionRecord {
        author: person(author),
        ..built(id)
    }
}

pub fn build_of(row: &VersionRecord) -> BuildHash {
    row.build.as_ref().unwrap().hash.clone()
}

/// The row of a person who uses this version, or `main`.
pub fn uses(name: &str, id: &str) -> (PersonId, PersonAccess) {
    let version = match id {
        "main" => AppVersion::Main,
        id => wish(id),
    };
    let row = PersonAccess::new_person().move_to(version).unwrap();
    (person(name), row)
}

pub fn named(row: &VersionRecord) -> NamedWish {
    NamedWish {
        version: row.id.clone(),
        family: row.family.clone(),
        build: build_of(row),
        author: row.author.clone(),
    }
}

pub fn all_passed(build: BuildHash) -> FactoryReport {
    let found = FactoryPart::ALL.map(|part| (part, Outcome::Passed)).into();
    FactoryReport { build, found }
}

#[derive(Debug, Clone)]
pub struct Stage {
    pub owners: Vec<PersonId>,
    pub wish: SharedWish,
    pub versions: Vec<VersionRecord>,
    pub approval: Option<Approval>,
    pub everyone: Vec<(PersonId, PersonAccess)>,
}

impl Stage {
    pub fn waiting() -> Self {
        let mut versions = vec![
            wish_of("steps", "ana"),
            wish_of("plan", "ben"),
            wish_of("list", "cleo"),
        ];
        versions[0].sharing = Sharing::WaitingForOwner;
        Self {
            owners: vec![person("olga"), person("otto")],
            wish: SharedWish {
                family: family("steps"),
                wishes: versions.iter().map(named).collect(),
                joined: BTreeSet::new(),
                factory: Some(all_passed(build_of(&versions[0]))),
                open: None,
            },
            everyone: vec![
                uses("ana", "steps"),
                uses("ben", "plan"),
                uses("cleo", "main"),
                uses("olga", "main"),
            ],
            versions,
            approval: None,
        }
    }

    pub fn facts(&self) -> Facts<'_> {
        Facts {
            owners: &self.owners,
            wish: &self.wish,
            versions: &self.versions,
            approval: self.approval.as_ref(),
            everyone: &self.everyone,
        }
    }

    pub fn row(&mut self, id: &str) -> &mut VersionRecord {
        let id = version(id);
        self.versions.iter_mut().find(|row| row.id == id).unwrap()
    }

    /// Everybody uses one version, so this replaces the row of the person.
    pub fn now_uses(&mut self, name: &str, id: &str) {
        let name_id = person(name);
        self.everyone.retain(|(person, _)| *person != name_id);
        self.everyone.push(uses(name, id));
    }

    /// An update built the picked wish again, and is over.
    pub fn is_built_again(&mut self) {
        self.versions.push(VersionRecord {
            id: version("steps-2"),
            family: family("steps"),
            sharing: Sharing::Candidate,
            ..wish_of("steps-2", "ana")
        });
    }

    pub fn is_approved_by(&mut self, name: &str) {
        self.approval = Some(Approval {
            build: hash("steps"),
            by: person(name),
            at: at(1_000),
            taken_back: None,
        });
    }

    pub fn approve(&self, name: &str, build: &str) -> Result<Approval, NotApproved> {
        approve(&click(name, build), &self.facts(), at(2_000))
    }
}

/// On a page that showed the build of this version.
pub fn click(name: &str, build: &str) -> Click {
    Click {
        by: person(name),
        build: hash(build),
    }
}
