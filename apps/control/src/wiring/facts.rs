//! What the owner says about the app of a release, from a file beside the releases.

use super::releases::{ReleaseFolder, damaged, open, whole};
use yours_core::ids::ReleaseId;
use yours_core::ports::updates::ReleaseError;
use yours_updates::record::AppFacts;

impl ReleaseFolder {
    /// For an update **to** this release: its journeys can be played in the release before it too. `Missing`: the
    /// owner has said nothing about it, and without that nobody can compare two versions.
    pub fn facts(&self, release: &ReleaseId) -> Result<AppFacts, ReleaseError> {
        let name = format!("{release}.facts.json");
        let file = open(&self.folder, &name)?.ok_or(ReleaseError::Missing)?;
        let facts = AppFacts::read(&whole(file, &name)?, release);
        facts.map_err(|why| damaged(format!("{name}: {why}")))
    }
}
