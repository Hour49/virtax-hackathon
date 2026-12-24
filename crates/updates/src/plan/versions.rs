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
pub struct Versions {
    all: BTreeMap<VersionId, InUse>,
    parents_first: Vec<VersionId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TreeError {
    #[error("{0} is built on a version that is not there")]
    ParentMissing(VersionId),
    /// The versions that go round in a circle or hang on one.
    #[error("versions are built on each other in a circle: {0:?}")]
    Circle(BTreeSet<VersionId>),
}

impl Versions {
    pub fn new(all: BTreeMap<VersionId, InUse>) -> Result<Self, TreeError> {
        let mut children: BTreeMap<&VersionId, Vec<&VersionId>> = BTreeMap::new();
        let mut parents_first = Vec::new();
        for (id, version) in &all {
            match &version.parent {
                AppVersion::Main => parents_first.push(id.clone()),
                AppVersion::Wish(parent) if all.contains_key(parent) => {
                    children.entry(parent).or_default().push(id);
                }
                AppVersion::Wish(_) => return Err(TreeError::ParentMissing(id.clone())),
            }
        }
        let mut next = 0;
        while let Some(parent) = parents_first.get(next) {
            let its = children.remove(parent).unwrap_or_default();
            parents_first.extend(its.into_iter().cloned());
            next += 1;
        }
        // Whoever has children left was never reached from the main app, and neither were they.
        let lost: BTreeSet<_> = children.into_values().flatten().cloned().collect();
        if !lost.is_empty() {
            return Err(TreeError::Circle(lost));
        }
        Ok(Self { all, parents_first })
    }

    pub fn get(&self, version: &VersionId) -> Option<&InUse> {
        self.all.get(version)
    }

    /// Every version once, and each parent before its children. The same versions always give the
    /// same order.
    pub fn parents_first(&self) -> Vec<&VersionId> {
        self.parents_first.iter().collect()
    }
}
