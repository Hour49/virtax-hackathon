//! Trying a shared version, and saying yes or no to it (spec 06, "Joining").
//!
//! Each answer is one write to the person's row, so nothing here can be left half done. The ledger learns from
//! the rows who joined: `Trials` of `crates/wishes` writes that down, as it does for every other yes.

use crate::joining::{Facts, NotOffered, Offer, Records, is_author, offer, records, uses};
use std::sync::Arc;
use yours_core::access::{AccessError, PersonAccess, Trial};
use yours_core::ids::{Epoch, FamilyId, PersonId, ReleaseId, VersionId};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, ChangeError, LiveStore, ReleaseState, StoreError};
use yours_core::ports::system::Clock;
use yours_core::serves::World;
use yours_core::sharing::SharedWish;
use yours_core::time::Time;
use yours_core::version::{Approval, UpdateRecord, VersionRecord};

/// How long a trial lasts, in seconds: as long as one of an own wish (starting value).
pub const LONGEST_TRIAL: u64 = 7 * 24 * 3600;

/// All that joining works with. It starts no machine: the router does, with the first page.
pub struct Ports {
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub clock: Arc<dyn Clock>,
}

/// All that the page shows before a yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trying {
    pub version: VersionId,
    /// The page sends it back with the answer, so that an old page can't answer a later trial.
    pub epoch: Epoch,
    pub until: Time,
    pub records: Records,
}

/// How a trial stands after an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// They use the shared version now.
    Joined,
    /// The trial is over, and their app is as it was before.
    Ended,
}

/// The text is what the person reads. `why` is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("there is no such version")]
    NoSuchVersion,
    #[error(transparent)]
    NotOffered(#[from] NotOffered),
    #[error("You are trying another version. Say yes or no to it first.")]
    OtherTrial,
    /// The trial goes on.
    #[error("You saved too much with this version. Delete something, then say yes again.")]
    TooManyRecords,
    /// Our own side is in trouble. A second click finds out what became of the first one.
    #[error("We can't do this right now. Please try again in a minute.")]
    Later { why: String },
}

fn later(why: impl ToString) -> Problem {
    let why = why.to_string();
    Problem::Later { why }
}

/// Why the row did not change.
fn refused(error: ChangeError) -> Problem {
    match error {
        ChangeError::GateClosed => NotOffered::Updating.into(),
        ChangeError::NotAllowed(AccessError::OtherTrial) => Problem::OtherTrial,
        ChangeError::TooManyRecords => Problem::TooManyRecords,
        ChangeError::NoSuchPerson | ChangeError::NotAllowed(_) | ChangeError::Store(_) => {
            later(error)
        }
    }
}

/// What a decision about any shared wish needs, apart from the wish.
struct Seen {
    row: PersonAccess,
    versions: Vec<VersionRecord>,
    live: ReleaseId,
    updates: Vec<UpdateRecord>,
}

/// Lets people try a shared version, and join it or not. It keeps nothing in memory.
///
/// Each call may be dropped at any moment. That is like a crash.
pub struct Joins {
    ports: Ports,
}

impl Joins {
    pub fn new(ports: Ports) -> Self {
        Self { ports }
    }

    /// Every shared version that this person could try now, for their page. It only reads.
    pub async fn offers(&self, person: &PersonId) -> Result<Vec<Offer>, Problem> {
        let seen = self.seen(person).await?;
        let wishes = self.ports.ledger.shared_wishes().await.map_err(later)?;
        let mut offers = Vec::new();
        for wish in wishes {
            let approval = self.approval(&wish, &seen).await?;
            if let Ok(offer) = offer(&seen.facts(person, &wish, approval.as_ref())) {
                offers.push(offer);
            }
        }
        Ok(offers)
    }

    /// "Try it". If they are trying it already, that trial goes on.
    ///
    /// An update or an owner's no can come between the look and the start. So when the trial has begun, it
    /// looks again, and ends the trial if the version is not offered any more.
    pub async fn start(&self, person: &PersonId, version: &VersionId) -> Result<Trying, Problem> {
        let family = self.family(version).await?;
        let (offered, row) = self.offered(person, version, &family).await?;
        match row.trial_at(self.ports.clock.now()) {
            Some(trial) if trial.version == *version => return Ok(shown(trial, offered.records)),
            Some(_) => return Err(Problem::OtherTrial),
            None => {}
        }
        let start = AccessChange::StartTrial {
            version: version.clone(),
            until: self.ports.clock.now().plus(LONGEST_TRIAL),
            copies: match &offered.records {
                Records::ComeAlong(copies) => Some(copies.clone()),
                Records::None | Records::StayBehind => None,
            },
        };
        let row = self.change(person, &start).await.map_err(refused)?;
        let trial = row.stored_trial();
        let trial = trial.ok_or_else(|| later("the trial did not begin"))?;
        match self.offered(person, version, &family).await {
            Ok(_) => Ok(shown(trial, offered.records)),
            // We don't know. The next click looks again.
            Err(problem @ Problem::Later { .. }) => Err(problem),
            Err(problem) => {
                self.end_trial(person, trial.epoch).await?;
                Err(problem)
            }
        }
    }

    /// What this person tries now, if it is a shared version. It only reads.
    pub async fn trying(&self, person: &PersonId) -> Result<Option<Trying>, Problem> {
        let seen = self.seen(person).await?;
        let Some(trial) = seen.row.trial_at(self.ports.clock.now()) else {
            return Ok(None);
        };
        let mut versions = seen.versions.iter();
        let Some(version) = versions.find(|row| row.id == trial.version) else {
            return Ok(None);
        };
        let wish = self.ports.ledger.shared_wish(&version.family).await;
        let Some(wish) = wish.map_err(later)? else {
            return Ok(None);
        };
        // Also without an approval: they still have to say no to it.
        let records = records(&seen.facts(person, &wish, None), version);
        Ok(Some(shown(trial, records)))
    }

    /// The first answer counts, and a yes after the time counts as none. If the version is not offered any
    /// more, a yes is refused with the reason. The trial goes on, and a no ends it.
    ///
    /// `Joined` means that the ledger knows it, too.
    pub async fn yes(
        &self,
        person: &PersonId,
        version: &VersionId,
        epoch: Epoch,
    ) -> Result<Stands, Problem> {
        let family = self.family(version).await?;
        let row = self.row(person).await?;
        let trial = row.trial_at(self.ports.clock.now());
        if trial.is_some_and(|trial| trial.epoch == epoch) {
            self.offered(person, version, &family).await?;
        }
        // Also if the row has no such trial: an earlier answer can still be on its way, and this waits for it.
        match self.change(person, &AccessChange::Accept { epoch }).await {
            Ok(_)
            | Err(ChangeError::NotAllowed(AccessError::NoSuchTrial | AccessError::TrialOver)) => {
                self.stands(person, &family).await
            }
            Err(error) => Err(refused(error)),
        }
    }

    pub async fn no(
        &self,
        person: &PersonId,
        version: &VersionId,
        epoch: Epoch,
    ) -> Result<Stands, Problem> {
        let family = self.family(version).await?;
        self.end_trial(person, epoch).await?;
        self.stands(person, &family).await
    }

    /// The wish family of a version that is shared, or on its way to it.
    async fn family(&self, version: &VersionId) -> Result<FamilyId, Problem> {
        let ledger = &self.ports.ledger;
        let row = ledger.version(version).await.map_err(later)?;
        let family = row.ok_or(Problem::NoSuchVersion)?.family;
        let wish = ledger.shared_wish(&family).await.map_err(later)?;
        wish.map(|_| family).ok_or(Problem::NoSuchVersion)
    }

    /// The offer of exactly this version, and the row of the person at that moment.
    async fn offered(
        &self,
        person: &PersonId,
        version: &VersionId,
        family: &FamilyId,
    ) -> Result<(Offer, PersonAccess), Problem> {
        let seen = self.seen(person).await?;
        let wish = self.ports.ledger.shared_wish(family).await;
        let wish = wish.map_err(later)?.ok_or(Problem::NoSuchVersion)?;
        let approval = self.approval(&wish, &seen).await?;
        let offer = offer(&seen.facts(person, &wish, approval.as_ref()))?;
        if offer.version != *version {
            // The page is old: there is a newer build.
            return Err(NotOffered::NotShared.into());
        }
        Ok((offer, seen.row))
    }

    /// How it stands now, when no answer is on its way any more.
    async fn stands(&self, person: &PersonId, family: &FamilyId) -> Result<Stands, Problem> {
        let ledger = &self.ports.ledger;
        let row = self.row(person).await?;
        // After the row: whatever it names is in the ledger by then.
        let versions = ledger.versions().await.map_err(later)?;
        let wish = ledger.shared_wish(family).await.map_err(later)?;
        let wish = wish.ok_or(Problem::NoSuchVersion)?;
        if !uses(row.version(), &wish, &versions) {
            return Ok(Stands::Ended);
        }
        if !wish.joined.contains(person) && !is_author(person, &wish, &versions) {
            ledger.add_joined(family, person).await.map_err(later)?;
        }
        Ok(Stands::Joined)
    }

    async fn seen(&self, person: &PersonId) -> Result<Seen, Problem> {
        let Ports {
            ledger, release, ..
        } = &self.ports;
        // The updates come first: what failed in one of them loses its build before that update is cleared up.
        let updates = ledger.updates().await.map_err(later)?;
        let row = self.row(person).await?;
        let versions = ledger.versions().await.map_err(later)?;
        let live = release.live(&World::Live).await.map_err(later)?;
        Ok(Seen {
            row,
            versions,
            live: live.release,
            updates,
        })
    }

    async fn approval(&self, wish: &SharedWish, seen: &Seen) -> Result<Option<Approval>, Problem> {
        let current = crate::approval::current(wish, &seen.versions);
        match current.and_then(|version| version.build.as_ref()) {
            Some(build) => self.ports.ledger.approval(&build.hash).await.map_err(later),
            None => Ok(None),
        }
    }

    async fn row(&self, person: &PersonId) -> Result<PersonAccess, Problem> {
        let row = self.ports.store.access(&World::Live, person).await;
        row.map_err(later)?
            .ok_or_else(|| later("we don't know this person"))
    }

    /// One transaction on the person's row. If it gives no answer, nobody knows whether it counted or is still
    /// on its way. The same call again waits for the row, so its answer is true.
    async fn change(
        &self,
        person: &PersonId,
        change: &AccessChange,
    ) -> Result<PersonAccess, ChangeError> {
        let Ports { store, clock, .. } = &self.ports;
        let send = || store.change_access(&World::Live, person, change, clock.now());
        match send().await {
            Err(ChangeError::Store(StoreError::Unknown { .. })) => send().await,
            answer => answer,
        }
    }

    /// Done when this trial is over, whoever ended it.
    async fn end_trial(&self, person: &PersonId, epoch: Epoch) -> Result<(), Problem> {
        let end = AccessChange::EndTrial { epoch };
        match self.change(person, &end).await {
            Ok(_) | Err(ChangeError::NotAllowed(AccessError::NoSuchTrial)) => Ok(()),
            Err(error) => Err(refused(error)),
        }
    }
}

impl Seen {
    fn facts<'a>(
        &'a self,
        person: &'a PersonId,
        wish: &'a SharedWish,
        approval: Option<&'a Approval>,
    ) -> Facts<'a> {
        Facts {
            person,
            row: &self.row,
            wish,
            versions: &self.versions,
            approval,
            live: &self.live,
            updates: &self.updates,
        }
    }
}

/// `records` is what a trial that begins now would do. This one does what is stored with it.
fn shown(trial: &Trial, records: Records) -> Trying {
    Trying {
        version: trial.version.clone(),
        epoch: trial.epoch,
        until: trial.until,
        records: match (&trial.copies, records) {
            (Some(copies), _) => Records::ComeAlong(copies.clone()),
            (None, Records::None) => Records::None,
            (None, Records::ComeAlong(_) | Records::StayBehind) => Records::StayBehind,
        },
    }
}
