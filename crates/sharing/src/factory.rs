//! The way into the factory and out of it. What it tests comes in a later part.

use yours_core::ids::BuildHash;
use yours_core::sharing::{FactoryPart, FactoryReport, Outcome};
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
pub fn enter(now: Sharing) -> Result<Sharing, NotNow> {
    match now {
        Sharing::Candidate | Sharing::FactoryFailed | Sharing::OwnerRefused => {
            Ok(Sharing::InFactory)
        }
        Sharing::Private | Sharing::InFactory | Sharing::WaitingForOwner | Sharing::Shared => {
            Err(NotNow::WrongState(now))
        }
    }
}

/// The owner is asked only if every part passed. A part that is unsure or missing did not pass.
pub fn leave(version: &VersionRecord, report: &FactoryReport) -> Result<Sharing, NotNow> {
    if version.sharing != Sharing::InFactory {
        return Err(NotNow::WrongState(version.sharing));
    }
    let build = version.build.as_ref().ok_or(NotNow::OtherBuild)?;
    if report.build != build.hash {
        return Err(NotNow::OtherBuild);
    }
    Ok(if has_passed(report, &build.hash) {
        Sharing::WaitingForOwner
    } else {
        Sharing::FactoryFailed
    })
}

/// Did exactly this build pass every part?
pub(crate) fn has_passed(report: &FactoryReport, build: &BuildHash) -> bool {
    let passed = |part| report.found.get(part) == Some(&Outcome::Passed);
    report.build == *build && FactoryPart::ALL.iter().all(passed)
}
