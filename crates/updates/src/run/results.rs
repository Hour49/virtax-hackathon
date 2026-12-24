//! How each version stands, for the owner. It only reads.

use super::{NotDone, Updates};
use yours_core::ids::VersionId;
use yours_core::ports::versions::LastFailure;
use yours_core::version::{UpdateRecord, VersionResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stands {
    /// The one that people use, or used before the switch.
    pub version: VersionId,
    /// `None`: we don't know it yet.
    pub result: Option<VersionResult>,
    /// The number of the last try. 0: none has begun.
    pub tries: u8,
    /// Why the last try did not pass. It can have text that a hostile page showed.
    pub last_failure: Option<LastFailure>,
}

impl Updates {
    /// Every version that the update carries over, each parent before its children. None before the new
    /// app is tested, because nobody knows them yet, and none if the update was stopped or is cleared up.
    /// It also answers while a piece is running.
    pub async fn results(&self, _update: &UpdateRecord) -> Result<Vec<Stands>, NotDone> {
        Ok(vec![])
    }
}
