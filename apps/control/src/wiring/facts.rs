//! What the owner says about the app of a release, from a file beside the releases.

use super::releases::{ReleaseFolder, damaged, failed, open, whole};
use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::{PersonId, ReleaseId};
use yours_core::ports::live::StoreError;
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{
    Compared, FourWay, Itself, NewRelease, ReleaseError, Releases, Twice, Worlds,
};
use yours_core::ports::versions::{CheckError, Observations, VisitError};
use yours_updates::compare::compare;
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

    /// Of all releases together. The owner wrote down each page, and in a test world more people do no harm, so it
    /// does not matter which release has them. A file that can't be used is left out: an update to its release is
    /// refused anyway.
    pub fn known(&self) -> Result<Known, ReleaseError> {
        let not_read = |error| failed("the folder of the releases", &error);
        let mut known = Known::default();
        for entry in fs::read_dir(&self.folder).map_err(not_read)? {
            let name = entry.map_err(not_read)?.file_name();
            let id = name.to_str().and_then(|name| name.strip_suffix(FACTS));
            let Some(id) = id.and_then(|id| ReleaseId::new(id).ok()) else {
                continue;
            };
            match self.facts(&id) {
                Ok(facts) => {
                    known.pages.extend(facts.known_pages);
                    let scenes = facts.journeys.iter().flat_map(|one| one.scenes.as_slice());
                    known
                        .people
                        .extend(scenes.map(|scene| scene.person.clone()));
                }
                Err(error) => {
                    tracing::warn!(release = %id, %error, "what the owner says about an app is left out");
                }
            }
        }
        Ok(known)
    }
}

/// What has to be known before anybody says which release comes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    pub pages: BTreeSet<String>,
    /// Everybody in the owner's journeys.
    pub people: BTreeSet<PersonId>,
}

/// The releases that an update can go to: the owner has said something about their app too. So an update without
/// that is refused before it begins, and not at its first comparison.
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
            let release = self.0.release(id).await?;
            self.facts(id).await?;
            Ok(release)
        })
    }
}

/// The recorder and the comparison, with what the owner says about the release that the update goes to.
pub struct Comparing {
    pub releases: WithFacts,
    pub observations: Arc<dyn Observations>,
    pub clock: Arc<dyn Clock>,
    /// From `Known`.
    pub people: BTreeSet<PersonId>,
}

impl Comparing {
    /// An error is never the fault of a version.
    async fn recorder(&self, release: &ReleaseId) -> Result<Recorder, CheckError> {
        let ours = |why: String| CheckError::from(VisitError::from(StoreError::Failed { why }));
        let facts = self.releases.facts(release).await;
        let facts = facts.map_err(|error| ours(error.to_string()))?;
        let outside = Outside {
            observations: self.observations.clone(),
            clock: self.clock.clone(),
            compare,
        };
        let recorder = Recorder::new(outside, facts, Limits::default());
        recorder.map_err(|error| ours(error.to_string()))
    }
}

impl FourWay for Comparing {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async move {
            let recorder = self.recorder(&worlds.release.id).await?;
            recorder.compare(worlds).await
        })
    }

    fn people(&self) -> BTreeSet<PersonId> {
        self.people.clone()
    }

    fn with_itself<'a>(&'a self, twice: &'a Twice<'a>) -> Answer<'a, Itself, CheckError> {
        Box::pin(async move {
            let recorder = self.recorder(&twice.release.id).await?;
            recorder.with_itself(twice).await
        })
    }
}
