//! How each version stands, for the owner. It only reads.

use super::{NotDone, Updates};
use crate::plan::{MOST_TRIES, no_is_final, result};
use std::collections::BTreeMap;
use yours_core::ids::VersionId;
use yours_core::ports::versions::LastFailure;
use yours_core::version::{NotSeen, Try, UpdateRecord, UpdateState, VersionResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stands {
    /// The one that people use, or used before the switch.
    pub version: VersionId,
    /// `None`: we don't know it yet.
    pub result: Option<VersionResult>,
    /// The number of the last try. 0: none has begun.
    pub tries: u8,
    /// Why each try did not pass, by its number. It can have text that a hostile page showed.
    pub failures: BTreeMap<u8, LastFailure>,
    /// What the comparison of the new build says nothing about.
    pub not_seen: NotSeen,
}

/// What comes after a try that has failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterFailure {
    AnotherTry,
    /// There were as many as there may be.
    NoTryLeft,
    /// The owner left it behind, because its check proves nothing. Nothing shows that it does not work.
    OwnerSaidNo,
}

impl Stands {
    /// For a version whose result is `Failed`. `update` is the one that it stands in.
    pub fn after_failure(&self, update: &UpdateRecord) -> AfterFailure {
        let row = update.versions.get(&self.version);
        if row
            .and_then(|row| row.tries.as_ref())
            .is_some_and(no_is_final)
        {
            AfterFailure::OwnerSaidNo
        } else if self.tries < MOST_TRIES {
            AfterFailure::AnotherTry
        } else {
            AfterFailure::NoTryLeft
        }
    }
}

impl Updates {
    /// Every version that the update carries over, each parent before its children. None before the new
    /// app is tested, because nobody knows them yet, and none if the update was stopped or is cleared up.
    /// It also answers while a piece is running.
    pub async fn results(&self, update: &UpdateRecord) -> Result<Vec<Stands>, NotDone> {
        let are_known = match update.state {
            UpdateState::Migrated
            | UpdateState::VersionsTested
            | UpdateState::Ready
            | UpdateState::Switching
            | UpdateState::Done => !update.cleared_up,
            UpdateState::Planned | UpdateState::Copied | UpdateState::Stopped => false,
        };
        if !are_known {
            return Ok(vec![]);
        }
        let versions = self.versions(update).await?;
        // After the switch, people use the new ones too, and those have no results of their own.
        let is_new = |id: &VersionId| {
            let mut rows = update
                .versions
                .values()
                .filter_map(|row| row.tries.as_ref());
            rows.any(|tries| matches!(&tries.last, Try::Built(new) if new.version == *id))
        };
        let stands = |id: &VersionId| {
            let row = update.versions.get(id);
            let tries = row.and_then(|row| row.tries.as_ref());
            let not_seen = match tries.map(|tries| &tries.last) {
                Some(Try::Built(new)) => new.not_seen.clone(),
                Some(Try::Running | Try::NotUsable) | None => NotSeen::default(),
            };
            Stands {
                version: id.clone(),
                result: result(update, &versions, id),
                tries: tries.map_or(0, |tries| tries.number),
                failures: row.map(|row| row.failures.clone()).unwrap_or_default(),
                not_seen,
            }
        };
        let all = versions.parents_first().into_iter();
        Ok(all.filter(|id| !is_new(id)).map(stands).collect())
    }
}
