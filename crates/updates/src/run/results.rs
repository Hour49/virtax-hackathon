//! How each version stands, for the owner. It only reads.

use super::{NotDone, Question, Updates, question};
use crate::plan::{
    MOST_TRIES, Versions, last_has_failed, needs_old_version, no_is_final, old_version, result,
};
use std::collections::BTreeMap;
use yours_core::ids::VersionId;
use yours_core::ports::versions::LastFailure;
use yours_core::version::{
    NotSeen, OldVersionSafety, TestedVersion, Try, UpdateRecord, UpdateState, VersionResult,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stands {
    /// The one that people use, or used before the switch.
    pub version: VersionId,
    /// `None`: we don't know it yet.
    pub result: Option<VersionResult>,
    /// The number of the last try. 0: none has begun.
    pub tries: u8,
    /// Why each try did not pass, by its number, without a try that passed in the end. It can have text that a hostile
    /// page showed.
    pub failures: BTreeMap<u8, LastFailure>,
    /// What the comparison of the new build says nothing about.
    pub not_seen: NotSeen,
    /// Only if it waits for the owner's answer. It is there as soon as the comparison says so, also while
    /// something runs.
    pub asks: Option<Asks>,
}

/// What the owner has to know before the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asks {
    pub question: Question,
    /// What becomes of its people without a yes, if no later try passes.
    pub old_version: OldVersionCan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldVersionCan {
    /// Its test is not over. Nobody may guess.
    StillChecking,
    Stay,
    /// Also if every round of its test ended without an answer.
    NotStay,
}

/// What comes after a try that has failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterFailure {
    /// It can also be on its way already.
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
        let tries = row.and_then(|row| row.tries.as_ref());
        let is_on_its_way = tries.is_some_and(|tries| !last_has_failed(tries));
        if tries.is_some_and(no_is_final) {
            AfterFailure::OwnerSaidNo
        } else if self.tries < MOST_TRIES || is_on_its_way {
            AfterFailure::AnotherTry
        } else {
            AfterFailure::NoTryLeft
        }
    }
}

/// The record keeps each reason, but the last try can still pass: the owner says yes after a no, or the only people
/// whose records it lost go to another version.
fn failures(row: &TestedVersion, result: Option<VersionResult>) -> BTreeMap<u8, LastFailure> {
    let mut all = row.failures.clone();
    let has_failed = match result {
        Some(VersionResult::Failed | VersionResult::ParentFailed) => true,
        Some(VersionResult::Passed | VersionResult::NeedsPerson | VersionResult::Unsure) | None => {
            false
        }
    };
    if let (false, Some(tries)) = (has_failed, &row.tries) {
        all.remove(&tries.number);
    }
    all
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
        let mut all = Vec::new();
        for id in versions.parents_first() {
            if is_new(id) {
                continue;
            }
            let row = update.versions.get(id);
            let tries = row.and_then(|row| row.tries.as_ref());
            let not_seen = match tries.map(|tries| &tries.last) {
                Some(Try::Built(new)) => new.not_seen.clone(),
                Some(Try::Running | Try::NotUsable) | None => NotSeen::default(),
            };
            let result = result(update, &versions, id);
            // After that, everybody's place is fixed.
            let is_asked =
                update.state == UpdateState::Migrated && result == Some(VersionResult::NeedsPerson);
            let asks = match question(update, id).filter(|_| is_asked) {
                Some(question) => Some(Asks {
                    question,
                    old_version: self.old_version_can(update, &versions, id).await?,
                }),
                None => None,
            };
            all.push(Stands {
                version: id.clone(),
                result,
                tries: tries.map_or(0, |tries| tries.number),
                failures: row.map(|row| failures(row, result)).unwrap_or_default(),
                not_seen,
                asks,
            });
        }
        Ok(all)
    }

    async fn old_version_can(
        &self,
        update: &UpdateRecord,
        versions: &Versions,
        id: &VersionId,
    ) -> Result<OldVersionCan, NotDone> {
        if self.old_test.is_running(id) {
            return Ok(OldVersionCan::StillChecking);
        }
        let known = |record: &UpdateRecord| match old_version(record, versions, id) {
            Some(OldVersionSafety::Safe) => Some(OldVersionCan::Stay),
            Some(OldVersionSafety::Unsafe) => Some(OldVersionCan::NotStay),
            None if needs_old_version(record, versions, id) => Some(OldVersionCan::StillChecking),
            None => None,
        };
        if let Some(known) = known(update) {
            return Ok(known);
        }
        // `update` can be from the middle of the last round, and that is over now.
        let now = self.going_on().await?;
        let known = now.as_ref().and_then(known);
        Ok(known.unwrap_or(OldVersionCan::NotStay))
    }
}
