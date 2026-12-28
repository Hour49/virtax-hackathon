//! The person's row says how a wish stands. The ledger and the machines follow it.

use super::ports::{later, moved_on};
use super::steps::Asked;
use super::{Ports, Problem, Stands};
use std::collections::BTreeSet;
use yours_core::access::{PersonAccess, Role, Trial};
use yours_core::choice::{NoReturn, may_return, works_with};
use yours_core::ids::{Epoch, FamilyId, PersonId};
use yours_core::ports::ledger::{Change, LedgerError, change_version};
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishState};

/// Its author said yes to it.
pub(super) fn is_accepted(record: &VersionRecord) -> bool {
    matches!(record.state, WishState::Accepted | WishState::Live)
}

/// `None`: it is not being tried any more, so there is nothing to write down.
fn with_yes(record: &VersionRecord) -> Option<VersionRecord> {
    (record.state == WishState::Trying).then(|| VersionRecord {
        state: WishState::Accepted,
        ..record.clone()
    })
}

/// The trial with this epoch, also when its time is up.
fn trial_of(row: &PersonAccess, epoch: Epoch) -> Option<&Trial> {
    row.stored_trial().filter(|trial| trial.epoch == epoch)
}

impl Ports {
    /// How the wish stands. Only a record that still says `Trying` changes, so an accepted wish never
    /// becomes anything else here.
    ///
    /// Whoever calls it has read before that the trial has begun. The row comes after that, and the record
    /// last. In any other order, a trial that begins right now or a yes from another tab would get lost.
    pub(super) async fn settle(&self, asked: &Asked, epoch: Epoch) -> Result<Stands, Problem> {
        let person = &asked.person;
        let mut row = self.row(person).await?;
        if trial_of(&row, epoch).is_some() && row.trial_at(self.clock.now()).is_none() {
            // The time is up. A yes can still be on its way, and this waits for it.
            self.end_trial(person, epoch).await?;
            row = self.row(person).await?;
        }
        let record = self.record(&asked.wish).await?;
        let trial = trial_of(&row, epoch);
        let stands = self.stands(asked, &row, trial, &record).await?;
        if record.state == WishState::Trying {
            match stands {
                Stands::Trying(_) => {}
                Stands::Accepted => self.accept(record).await?,
                Stands::Ended => self.remove(asked, WishState::Refused).await?,
            }
        }
        Ok(stands)
    }

    /// Somebody else can have written down the same yes.
    async fn accept(&self, record: VersionRecord) -> Result<(), Problem> {
        let changed = change_version(&*self.ledger, record, with_yes).await;
        match changed.map_err(later)? {
            Change::NotNeeded(now) if !is_accepted(&now) => Err(moved_on(&now)),
            Change::Stored | Change::NotNeeded(_) => Ok(()),
        }
    }

    /// The answer of `settle`, read in the same order, but nothing changes and nobody waits for the row. So
    /// if the time runs out while a yes is still on its way, this says `Ended` until the yes has arrived.
    pub(super) async fn look(&self, asked: &Asked, epoch: Epoch) -> Result<Stands, Problem> {
        let row = self.row(&asked.person).await?;
        let trial = row.trial_at(self.clock.now());
        let trial = trial.filter(|trial| trial.epoch == epoch);
        let record = self.record(&asked.wish).await?;
        self.stands(asked, &row, trial, &record).await
    }

    /// While the record says `Trying`, the row counts. `trial` is the one of this wish, if it still runs.
    async fn stands(
        &self,
        asked: &Asked,
        row: &PersonAccess,
        trial: Option<&Trial>,
        record: &VersionRecord,
    ) -> Result<Stands, Problem> {
        let is_open = record.state == WishState::Trying;
        if let Some(trial) = trial.filter(|_| is_open) {
            return Ok(Stands::Trying(Box::new(asked.shown(trial.until))));
        }
        let own = AppVersion::Wish(asked.wish.clone());
        // Whoever has a version that is built on this one has said yes to this one, too. This relies on the
        // pages: they build a wish on the version in use, and never on one that is only being tried.
        let is_used = is_open && (*row.version() == own || self.is_built_on(&own).await?);
        Ok(if is_used || is_accepted(record) {
            Stands::Accepted
        } else {
            Stands::Ended
        })
    }

    /// Whoever uses a version that the ledger calls `Trying` has said yes to it. And whoever uses a shared
    /// version that is not their own, or something built on one, has joined it.
    pub(super) async fn write_down_yes(
        &self,
        person: &PersonId,
        used: &AppVersion,
    ) -> Result<(), LedgerError> {
        let mut next = used.clone();
        let mut seen = BTreeSet::new();
        while let AppVersion::Wish(id) = next {
            // Damaged rows could lead in a circle.
            if !seen.insert(id.clone()) {
                break;
            }
            let Some(record) = self.ledger.version(&id).await? else {
                break;
            };
            next = record.parent.clone();
            if record.author != *person {
                self.write_down_joined(person, &record.family).await?;
            }
            if seen.len() == 1 {
                let _ = change_version(&*self.ledger, record, with_yes).await?;
            }
        }
        Ok(())
    }

    async fn write_down_joined(
        &self,
        person: &PersonId,
        family: &FamilyId,
    ) -> Result<(), LedgerError> {
        match self.ledger.shared_wish(family).await? {
            Some(shared) if !shared.joined.contains(person) => {
                self.ledger.add_joined(family, person).await
            }
            Some(_) | None => Ok(()),
        }
    }

    /// May they use this version now? The updates are read first: what failed in one of them loses its
    /// build before that update is cleared up.
    pub(super) async fn may_go(&self, person: &PersonId, to: &AppVersion) -> Result<(), Problem> {
        let AppVersion::Wish(id) = to else {
            return Ok(());
        };
        let updates = self.ledger.updates().await.map_err(later)?;
        let record = self.record(id).await?;
        // Somebody else's version can be theirs, too: they may have joined it. It is a way into it, so the roles of now count
        // (spec 13, rule 1), and whoever has another one learns no more than about a version that isn't there.
        let shared = if record.author == *person {
            None
        } else {
            let role = self.role(person).await?;
            if !Role::is_the_same(role, self.role(&record.author).await?) {
                return Err(Problem::NoSuchWish);
            }
            let shared = self.ledger.shared_wish(&record.family).await;
            shared.map_err(later)?
        };
        let live = self.release.live(&World::Live).await.map_err(later)?;
        let build = record.build.as_ref();
        match may_return(person, &record, shared.as_ref(), &updates) {
            Ok(()) if build.is_some_and(|build| works_with(id, build, &live.release, &updates)) => {
                Ok(())
            }
            // Only an update can carry it over to another release.
            Ok(()) => Err(Problem::Changed),
            Err(NoReturn::Updating) => Err(Problem::Updating),
            // An update has built it again as another version, or has left it behind.
            Err(NoReturn::NotUsable) if is_accepted(&record) => Err(Problem::Changed),
            Err(NoReturn::NotUsable | NoReturn::NotTheirs) => Err(Problem::NoSuchWish),
        }
    }
}
