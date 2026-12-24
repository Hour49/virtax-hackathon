//! The update's row in the ledger. It is the only state of the run, and it is stored before anything that
//! it speaks of begins.
//!
//! The run and the owner write into the same row, also at the same time. So every store holds `Alone`, reads the
//! row again, and changes only what it is about.

use super::{NotDone, Updates};
use crate::plan::{Event, Refused, Versions, apply};
use futures_util::lock::MutexGuard;
use std::collections::BTreeMap;
use yours_core::ports::ledger::LedgerError;
use yours_core::version::{UpdateRecord, UpdateState};

/// Why a piece of work did not come to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Halt {
    /// A failure of our own, or no answer about the new release. Nothing was decided, and the same piece
    /// comes again.
    NotNow(String),
    /// The same, and the version that is built or tested can have caused it. Whoever began the go or the
    /// round looks at the plain new app then, and answers `NotNow`.
    Unclear(String),
    /// The new release can't be used. The update ends, and nobody is moved.
    Stop(String),
}

pub(super) fn not_now(why: impl ToString) -> Halt {
    Halt::NotNow(why.to_string())
}

/// The update that is going on, and the versions that it is about.
pub(super) struct Going {
    pub record: UpdateRecord,
    pub versions: Versions,
    /// The plain new app was quick enough in this piece of work.
    pub server_is_quick: bool,
}

impl Going {
    pub fn new(record: UpdateRecord, versions: Versions) -> Self {
        Self {
            record,
            versions,
            server_is_quick: false,
        }
    }

    /// For events that are about no version.
    pub fn without_versions(record: UpdateRecord) -> Result<Self, NotDone> {
        let versions = Versions::new(BTreeMap::new())?;
        Ok(Self::new(record, versions))
    }
}

/// Nobody else stores the row until it is dropped.
pub(super) struct Alone<'a>(#[expect(dead_code)] MutexGuard<'a, ()>);

/// The record after all of these events.
pub(super) fn after(going: &Going, events: &[Event]) -> Result<UpdateRecord, Refused> {
    let mut next = going.record.clone();
    for event in events {
        next = apply(&next, &going.versions, event)?;
    }
    Ok(next)
}

impl Updates {
    pub(super) async fn alone(&self) -> Alone<'_> {
        Alone(self.row.lock().await)
    }

    /// The row as it is now. The owner can have answered since it was read.
    pub(super) async fn alone_with(&self, going: &mut Going) -> Result<Alone<'_>, NotDone> {
        let alone = self.alone().await;
        going.record = self.going_on().await?.ok_or(NotDone::NoUpdate)?;
        Ok(alone)
    }

    /// `None`: no update is going on.
    pub(super) async fn going_on(&self) -> Result<Option<UpdateRecord>, LedgerError> {
        let all = self.parts.ledger.updates().await?;
        Ok(all.into_iter().find(|update| !update.cleared_up))
    }

    pub(super) async fn store(
        &self,
        _alone: &Alone<'_>,
        going: &mut Going,
        next: UpdateRecord,
    ) -> Result<(), LedgerError> {
        if next != going.record {
            let was = Some(&going.record);
            self.parts.ledger.replace_update(was, &next).await?;
            going.record = next;
        }
        self.old_test.ends_if_needless(going);
        Ok(())
    }

    /// Stores all of these events at once, or none.
    pub(super) async fn tell(&self, going: &mut Going, events: &[Event]) -> Result<(), NotDone> {
        let alone = self.alone_with(going).await?;
        let next = after(going, events)?;
        Ok(self.store(&alone, going, next).await?)
    }

    /// The first reason stays.
    pub(super) async fn stops(&self, going: &mut Going, why: &str) -> Result<(), NotDone> {
        let alone = self.alone_with(going).await?;
        let mut next = after(going, &[Event::Stopped])?;
        next.why_stopped.get_or_insert_with(|| why.to_owned());
        Ok(self.store(&alone, going, next).await?)
    }

    /// A switch that went back leaves an update that is stopped and does not say why.
    pub(super) async fn says_why(
        &self,
        record: UpdateRecord,
        why: &str,
    ) -> Result<UpdateRecord, NotDone> {
        let is_missing = record.state == UpdateState::Stopped && record.why_stopped.is_none();
        let mut going = Going::without_versions(record)?;
        if is_missing {
            self.stops(&mut going, why).await?;
        }
        Ok(going.record)
    }
}
