//! The way into the factory and out of it. What it tests comes in a later part.

use yours_core::sharing::FactoryReport;
use yours_core::version::{Sharing, VersionRecord};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotNow {
    #[error("this does not fit a version that is {0:?}")]
    WrongState(Sharing),
    #[error("this is about another build")]
    OtherBuild,
}

/// A candidate goes in. So does a version that failed there or that the owner refused, as often as the owner
/// wants. Nothing goes in again by itself, so an unsure test can't keep the factory busy for ever.
///
/// `now` is what `approval::stands` says.
pub fn enter(_now: Sharing) -> Result<Sharing, NotNow> {
    super::not_built()
}

/// The owner is asked only if every part passed. A part that is unsure or missing did not pass.
pub fn leave(_version: &VersionRecord, _report: &FactoryReport) -> Result<Sharing, NotNow> {
    super::not_built()
}
