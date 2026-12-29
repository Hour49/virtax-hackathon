//! What the trials ask of the outside, in our own words for what can go wrong.

use super::settle::is_accepted;
use super::steps::Asked;
use super::{Ports, Problem};
use crate::kind::HasKind;
use yours_core::access::{AccessError, PersonAccess, Role};
use yours_core::ids::{Epoch, PersonId, VersionId};
use yours_core::ports::fleet::Retire;
use yours_core::ports::ledger::{Change, change_version};
use yours_core::ports::live::{AccessChange, ChangeError, StoreError};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishState};

pub(super) fn later(error: impl HasKind + ToString) -> Problem {
    let (kind, why) = (error.kind(), error.to_string());
    Problem::Later { kind, why }
}

/// The record of a wish says something else than what has to be written now.
pub(super) fn moved_on(now: &VersionRecord) -> Problem {
    Problem::Later {
        kind: "the wish has another state by now",
        why: format!("the wish is {:?} by now", now.state),
    }
}

/// Why the row did not change.
pub(super) fn refused(error: ChangeError) -> Problem {
    match error {
        // Nothing was stored. A copy for an update takes up to 5 seconds, and a switch a little longer.
        ChangeError::GateClosed => Problem::Updating,
        ChangeError::TooManyRecords => Problem::TooManyRecords,
        // Perhaps of a shared version, which another part of the program has started.
        ChangeError::NotAllowed(AccessError::OtherTrial) => Problem::OtherTrial,
        ChangeError::NoSuchPerson | ChangeError::NotAllowed(_) | ChangeError::Store(_) => {
            later(error)
        }
    }
}

impl Ports {
    /// As it is saved. A change that is still on its way is not in it.
    pub(super) async fn row(&self, person: &PersonId) -> Result<PersonAccess, Problem> {
        let row = self.store.access(&World::Live, person).await;
        row.map_err(later)?
            .ok_or_else(|| later("we don't know this person"))
    }

    /// From the live database. `None`: it has no such person.
    pub(super) async fn role(&self, person: &PersonId) -> Result<Option<Role>, Problem> {
        self.store.role(&World::Live, person).await.map_err(later)
    }

    pub(super) async fn record(&self, wish: &VersionId) -> Result<VersionRecord, Problem> {
        let record = self.ledger.version(wish).await.map_err(later)?;
        record.ok_or(Problem::NoSuchWish)
    }

    /// Changes this record. If others have changed it since it was read, `decide` decides again. `None`
    /// from it means that the record says something else by now, and that is an error here.
    pub(super) async fn save(
        &self,
        record: VersionRecord,
        decide: impl Fn(&VersionRecord) -> Option<VersionRecord> + Send + Sync,
    ) -> Result<(), Problem> {
        let saved = change_version(&*self.ledger, record, decide).await;
        match saved.map_err(later)? {
            Change::Stored => Ok(()),
            Change::NotNeeded(now) => Err(moved_on(&now)),
        }
    }

    /// One transaction on the person's row. If it gives no answer, nobody knows whether it counted or is
    /// still on its way. The same call again waits for the row, so its answer is true.
    pub(super) async fn change(
        &self,
        person: &PersonId,
        change: &AccessChange,
    ) -> Result<PersonAccess, ChangeError> {
        let send = || {
            let now = self.clock.now();
            self.store.change_access(&World::Live, person, change, now)
        };
        match send().await {
            Err(ChangeError::Store(StoreError::Unknown { .. })) => send().await,
            answer => answer,
        }
    }

    /// Done when this trial is over, whoever ended it. It waits for the row, so what the row says about the
    /// trial after it is final.
    pub(super) async fn end_trial(&self, person: &PersonId, epoch: Epoch) -> Result<(), Problem> {
        let end = AccessChange::EndTrial { epoch };
        match self.change(person, &end).await {
            Ok(_) | Err(ChangeError::NotAllowed(AccessError::NoSuchTrial)) => Ok(()),
            Err(error) => Err(refused(error)),
        }
    }

    /// The row when nothing is on its way to it any more. No trial has the first epoch, so this call ends
    /// none: it only waits for the row.
    pub(super) async fn final_row(&self, person: &PersonId) -> Result<PersonAccess, Problem> {
        self.end_trial(person, Epoch::FIRST).await?;
        self.row(person).await
    }

    /// Is another wish built on this version?
    pub(super) async fn is_built_on(&self, version: &AppVersion) -> Result<bool, Problem> {
        let all = self.ledger.versions().await.map_err(later)?;
        Ok(all.iter().any(|one| one.parent == *version))
    }

    /// The only way by which machines and clean points of a wish go away here. It never takes a version
    /// that its author uses. While others are built on it, they need its build and its check, so only its
    /// machines go.
    pub(super) async fn retire(&self, asked: &Asked) -> Result<(), Problem> {
        let own = AppVersion::Wish(asked.wish.clone());
        if *self.row(&asked.person).await?.version() == own {
            return Err(later("the version is in use, so it stays"));
        }
        let what = if self.is_built_on(&own).await? {
            Retire::Machines(asked.wish.clone())
        } else {
            Retire::Version(asked.wish.clone())
        };
        self.fleet.retire(&what).await.map_err(later)
    }

    /// The wish has ended, and nothing of it is left.
    pub(super) async fn remove(&self, asked: &Asked, state: WishState) -> Result<(), Problem> {
        self.retire(asked).await?;
        // Read only now: the fleet takes the build out of it.
        let record = self.record(&asked.wish).await?;
        // A yes is never replaced by an end.
        let ended = |now: &VersionRecord| {
            (!is_accepted(now)).then(|| VersionRecord {
                state,
                ..now.clone()
            })
        };
        self.save(record, ended).await
    }
}
