//! What sharing asks of the outside (spec 06). `apps/control` connects the sides.

use crate::Answer;
use crate::sharing::FactoryReport;
use crate::version::VersionRecord;

/// The tests that a build has to pass before the owner is asked.
pub trait Factory: Send + Sync {
    /// Runs every part on the build of this version, in test worlds of its own. Whatever the version does,
    /// also when it is silent, slow or never starts, is a `Failed` or `Unsure` in the report, and never an
    /// error. A part that isn't built yet is `Unsure`.
    ///
    /// After an answer, nothing of it is left. It can be cut off at any moment. So it first removes what an
    /// earlier call for this version left, and the same call can come again.
    fn inspect<'a>(
        &'a self,
        version: &'a VersionRecord,
    ) -> Answer<'a, FactoryReport, FactoryNotNow>;
}

/// Our own side is in trouble. It says nothing about the version, so the same call comes again later.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the factory can't work now: {why}")]
pub struct FactoryNotNow {
    pub why: String,
}
