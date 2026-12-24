//! The finished wishes of first test 2, as the ledger and the fleet want them.

use std::path::Path;
use yours_core::formats::change::SourceFile;
use yours_core::version::VersionRecord;

/// A version that somebody in the demo already has.
#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    /// Its clean point is a placeholder until `Fleet::publish` has answered.
    pub record: VersionRecord,
    /// Every changed file, whole.
    pub files: Vec<SourceFile>,
}

#[derive(Debug, thiserror::Error)]
pub enum VersionsError {
    #[error("cannot read the school app: {0}")]
    App(#[from] std::io::Error),
    /// A frozen answer that doesn't fit the app of this checkout.
    #[error("the finished wish of {person} does not fit: {why}")]
    DoesNotFit { person: &'static str, why: String },
}

/// Ana's and Mira's, in this order. `app` is the folder of the first release. Not built yet.
pub fn finished(_app: &Path) -> Result<Vec<Finished>, VersionsError> {
    Ok(vec![])
}
