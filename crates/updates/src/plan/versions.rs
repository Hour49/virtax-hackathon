//! The versions that an update has to move, as a tree.

use std::collections::{BTreeMap, BTreeSet};
use yours_core::ids::{BuildHash, PersonId, VersionId};
use yours_core::serves::AppVersion;

/// A version that people use, or that such a version is built on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InUse {
    pub parent: AppVersion,
    /// The build that runs now.
    pub build: BuildHash,
    /// Who uses it, also those who are on the main app until there is a new build.
    pub people: BTreeSet<PersonId>,
}

/// Every parent is there, and nobody is their own ancestor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions(BTreeMap<VersionId, InUse>);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TreeError {
    #[error("{0} is built on a version that is not there")]
    ParentMissing(VersionId),
    /// The versions that go round in a circle or hang on one.
    #[error("versions are built on each other in a circle: {0:?}")]
    Circle(BTreeSet<VersionId>),
}

impl Versions {
    pub fn new(_: BTreeMap<VersionId, InUse>) -> Result<Self, TreeError> {
        super::not_built()
    }

    pub fn get(&self, version: &VersionId) -> Option<&InUse> {
        self.0.get(version)
    }

    /// Every version once, and each parent before its children. The same versions always give the
    /// same order.
    pub fn parents_first(&self) -> Vec<&VersionId> {
        super::not_built()
    }
}
