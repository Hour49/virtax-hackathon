//! The person's row says how a wish stands. The ledger and the machines follow it.

use super::ports::later;
use super::steps::Asked;
use super::{Ports, Problem, Stands};
use yours_core::access::PersonAccess;
use yours_core::choice::{NoReturn, may_return};
use yours_core::ids::{Epoch, PersonId};
use yours_core::ports::ledger::LedgerError;
use yours_core::serves::{AppVersion, World};
use yours_core::version::{VersionRecord, WishState};

/// Its author said yes to it.
fn is_accepted(record: &VersionRecord) -> bool {
    matches!(record.state, WishState::Accepted | WishState::Live)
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
        let has_trial = |row: &PersonAccess| {
            let trial = row.stored_trial();
            trial.is_some_and(|trial| trial.epoch == epoch)
        };
        if has_trial(&row) && row.trial_at(self.clock.now()).is_none() {
            // The time is up. A yes can still be on its way, and this waits for it.
            self.end_trial(person, epoch).await?;
            row = self.row(person).await?;
        }
        let record = self.record(&asked.wish).await?;
        if record.state != WishState::Trying {
            let is_theirs = is_accepted(&record);
            return Ok(if is_theirs {
                Stands::Accepted
            } else {
                Stands::Ended
            });
        }
        if let Some(trial) = row.stored_trial().filter(|_| has_trial(&row)) {
            return Ok(Stands::Trying(Box::new(asked.shown(trial.until))));
        }
        let own = AppVersion::Wish(asked.wish.clone());
        // Whoever has a version that is built on this one has said yes to this one, too.
        if *row.version() == own || self.is_built_on(&own).await? {
            let state = WishState::Accepted;
            self.save(&VersionRecord { state, ..record }).await?;
            return Ok(Stands::Accepted);
        }
        self.remove(asked, WishState::Refused).await?;
        Ok(Stands::Ended)
    }

    /// Whoever uses a version that the ledger calls `Trying` has said yes to it.
    pub(super) async fn write_down_yes(&self, used: &AppVersion) -> Result<(), LedgerError> {
        let AppVersion::Wish(id) = used else {
            return Ok(());
        };
        let record = self.ledger.version(id).await?;
        match record.filter(|record| record.state == WishState::Trying) {
            Some(record) => {
                let state = WishState::Accepted;
                let record = VersionRecord { state, ..record };
                self.ledger.save_version(&record).await
            }
            None => Ok(()),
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
        let live = self.release.live(&World::Live).await.map_err(later)?;
        let build = record.build.as_ref();
        match may_return(person, &record, &updates) {
            Ok(()) if build.is_some_and(|build| build.release == live.release) => Ok(()),
            // Only an update can carry it over to another release.
            Ok(()) => Err(Problem::Changed),
            Err(NoReturn::Updating) => Err(Problem::Updating),
            // An update has built it again as another version, or has left it behind.
            Err(NoReturn::NotUsable) if is_accepted(&record) => Err(Problem::Changed),
            Err(NoReturn::NotUsable | NoReturn::NotTheirs) => Err(Problem::NoSuchWish),
        }
    }
}
