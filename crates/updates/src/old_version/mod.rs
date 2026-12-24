//! Does an old version still work with the new data, beside the new app (spec 05, "Is the old version
//! still safe?")?

use crate::copy::Copier;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::UpdateId;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::updates::{NewRelease, OldWithNew, Releases};
use yours_core::ports::versions::{CheckError, Checks, Observations};
use yours_core::version::{OldVersionSafety, VersionRecord};

/// Texts of the owner's checks that are shorter prove nothing: they could stand on a page by chance.
pub const SHORTEST_TEXT: usize = 8;

pub struct Parts {
    pub ledger: Arc<dyn Ledger>,
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub fleet: Arc<dyn Fleet>,
    /// For the checks of the release that the old version was built for.
    pub releases: Arc<dyn Releases>,
    pub checks: Arc<dyn Checks>,
    pub observations: Arc<dyn Observations>,
    /// The one of the run.
    pub copier: Arc<Copier>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

/// The real side of the port.
pub struct Mixed {
    #[expect(dead_code, reason = "the test itself is not built yet")]
    parts: Parts,
}

impl Mixed {
    pub fn new(parts: Parts) -> Self {
        Self { parts }
    }
}

impl OldWithNew for Mixed {
    fn test<'a>(
        &'a self,
        _: &'a UpdateId,
        _: &'a VersionRecord,
        _: &'a NewRelease,
    ) -> Answer<'a, Option<OldVersionSafety>, CheckError> {
        Box::pin(async { Ok(None) })
    }
}
