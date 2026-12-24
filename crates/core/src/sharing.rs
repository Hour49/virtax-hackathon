//! What the ledger keeps about a version that many people are to share (spec 06). Where it stands is in
//! `VersionRecord::sharing`, and the owner's yes is an `Approval`.

use crate::ids::{BuildHash, FamilyId, PersonId, VersionId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Wishes that the owner named as alike, and one of them that serves all their people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedWish {
    /// The family of the wish that was picked. It stays the same in every rebuild. The code of the wish
    /// names it, so another family would need another build.
    pub family: FamilyId,
    /// All of them, in the owner's order, also the one that was picked.
    pub wishes: Vec<NamedWish>,
    /// Everyone who ever said yes to the shared version. Nobody is taken out again.
    pub joined: BTreeSet<PersonId>,
    /// What the factory found last. It counts for its own build only.
    pub factory: Option<FactoryReport>,
}

/// A wish as it was when the owner named it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedWish {
    pub version: VersionId,
    pub family: FamilyId,
    pub build: BuildHash,
    pub author: PersonId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactoryReport {
    pub build: BuildHash,
    /// A part that is missing did not run.
    pub found: BTreeMap<FactoryPart, Outcome>,
}

/// What a build has to pass before the owner is asked. The notes of the AI are no part: they decide
/// nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactoryPart {
    /// Its own check, and the owner's checks of the live release.
    Checks,
    Attacks,
    /// Nothing of one person shows up at the next one on the same machine.
    Marker,
}

impl FactoryPart {
    pub const ALL: [Self; 3] = [Self::Checks, Self::Attacks, Self::Marker];
}

/// What one test says about one build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed,
    /// It could not run to its end. It never counts as passed.
    Unsure,
}
