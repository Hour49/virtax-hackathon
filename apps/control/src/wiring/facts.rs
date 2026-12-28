//! What the owner says about the app of a release, from a file beside the releases.

use super::releases::{ReleaseFolder, damaged, failed, open, whole};
use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::{PersonId, ReleaseId};
use yours_core::ports::live::{Names, StoreError};
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{
    Compared, FourWay, Itself, NewRelease, ReleaseError, Releases, Twice, Worlds,
};
use yours_core::ports::versions::{CheckError, Observations, VisitError};
use yours_updates::compare::{CompareInput, Comparison};
use yours_updates::record::{AppFacts, Limits, Outside, Recorder};

const FACTS: &str = ".facts.json";

impl ReleaseFolder {
    /// For an update **to** this release: its journeys can be played in the release before it too. `Missing`: the
    /// owner has said nothing about it, and without that nobody can compare two versions.
    pub fn facts(&self, release: &ReleaseId) -> Result<AppFacts, ReleaseError> {
        let name = format!("{release}{FACTS}");
        let file = open(&self.folder, &name)?.ok_or(ReleaseError::Missing)?;
        let facts = AppFacts::read(&whole(file, &name)?, release);
        facts.map_err(|why| damaged(format!("{name}: {why}")))
    }

    /// The pages of all releases together, for whoever has to know them before anybody says which release comes.
    /// The owner wrote down each one, so it does not matter which release has it. A file that can't be used is
    /// left out: an update to its release is refused anyway.
    pub fn known_pages(&self) -> Result<BTreeSet<String>, ReleaseError> {
        let not_read = |error| failed("the folder of the releases", &error);
        let mut known = BTreeSet::new();
        for entry in fs::read_dir(&self.folder).map_err(not_read)? {
            let name = entry.map_err(not_read)?.file_name();
            let id = name.to_str().and_then(|name| name.strip_suffix(FACTS));
            let Some(id) = id.and_then(|id| ReleaseId::new(id).ok()) else {
                continue;
            };
            match self.facts(&id) {
                Ok(facts) => known.extend(facts.known_pages),
                Err(error) => {
                    tracing::warn!(release = %id, %error, "what the owner says about an app is left out");
                }
            }
        }
        Ok(known)
    }
}

/// The releases that an update can go to: the owner has said something about their app too. So an update without
/// that is refused before it begins, and not at its first comparison. The same goes for more steps than the comparison
/// plays.
pub struct WithFacts(pub Arc<ReleaseFolder>);

impl WithFacts {
    async fn facts(&self, release: &ReleaseId) -> Result<AppFacts, ReleaseError> {
        let (folder, id) = (self.0.clone(), release.clone());
        let read = tokio::task::spawn_blocking(move || folder.facts(&id)).await;
        let facts = read.unwrap_or_else(|error| Err(failed("the reading", &error)));
        facts.map_err(|error| match error {
            // The release itself is there, or nobody would ask.
            ReleaseError::Missing => damaged(format!("there is no {release}{FACTS}")),
            ReleaseError::Damaged { .. } | ReleaseError::Failed { .. } => error,
        })
    }
}

impl Releases for WithFacts {
    fn release<'a>(&'a self, id: &'a ReleaseId) -> Answer<'a, NewRelease, ReleaseError> {
        Box::pin(async move {
            let mut release = self.0.release(id).await?;
            let facts = self.facts(id).await?;
            match facts.can_be_played(&release.owner_checks, &Limits::default()) {
                Ok(()) => {
                    release.endless_pages = facts.endless_pages;
                    Ok(release)
                }
                Err(CheckError::BadCheck { why } | CheckError::NotTyped { why }) => {
                    Err(damaged(why))
                }
                Err(error @ (CheckError::NotBegun(_) | CheckError::Visit(_))) => {
                    Err(damaged(error.to_string()))
                }
            }
        })
    }
}

/// The recorder and the comparison, with what the owner says about the release that the update goes to.
pub struct Comparing {
    pub releases: WithFacts,
    pub observations: Arc<dyn Observations>,
    pub names: Arc<dyn Names>,
    pub clock: Arc<dyn Clock>,
    /// `compare::compare`. Only a test takes another one.
    pub compare: fn(&CompareInput) -> Comparison,
}

impl Comparing {
    /// An error is never the fault of a version.
    async fn recorder(&self, release: &ReleaseId) -> Result<Recorder, CheckError> {
        let ours = |why: String| CheckError::NotBegun(StoreError::Failed { why });
        let facts = self.releases.facts(release).await;
        let facts = facts.map_err(|error| ours(error.to_string()))?;
        let outside = Outside {
            observations: self.observations.clone(),
            names: self.names.clone(),
            clock: self.clock.clone(),
            compare: self.compare,
        };
        let recorder = Recorder::new(outside, facts, Limits::default());
        recorder.map_err(|error| ours(error.to_string()))
    }
}

/// People's pages use the same threads as we do, and large pages keep a comparison busy for a while. So it gets a thread
/// of its own.
///
/// If the update is stopped meanwhile, the work goes on to its end and its result goes nowhere. It stores nothing.
///
/// A panic is never "the same". A page of the version can have caused it, so it is no `NotBegun`: that costs the version
/// nothing, and the update would try again for ever.
async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, CheckError> + Send + 'static,
) -> Result<T, CheckError> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| {
        // Without the words of the panic: they can have a page in them.
        let why = "the comparison did not come to its end".to_owned();
        Err(VisitError::Store(StoreError::Failed { why }).into())
    })
}

impl FourWay for Comparing {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async move {
            let recorder = self.recorder(&worlds.release.id).await?;
            let input = recorder.record(worlds).await?;
            let people = worlds.people.to_vec();
            aside(move || recorder.judges(&input, &people)).await
        })
    }

    fn people<'a>(&'a self, release: &'a NewRelease) -> Answer<'a, BTreeSet<PersonId>, CheckError> {
        Box::pin(async move {
            let recorder = self.recorder(&release.id).await?;
            recorder.people(release).await
        })
    }

    fn with_itself<'a>(&'a self, twice: &'a Twice<'a>) -> Answer<'a, Itself, CheckError> {
        Box::pin(async move {
            let recorder = self.recorder(&twice.release.id).await?;
            let input = recorder.record_twice(twice).await?;
            aside(move || recorder.judges_itself(&input)).await
        })
    }
}
