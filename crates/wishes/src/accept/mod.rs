//! Second half of a wish: clean point, trial, yes or no.
//!
//! The person's row in the live database alone says how a wish stands. The ledger and the machines
//! follow it.

mod ports;
mod settle;
mod steps;
#[cfg(test)]
pub(crate) mod tests;

use crate::build::{Builder, Card, End, NotNoticed, NotYet, OwnerChecks};
use crate::kind::Kind;
use crate::owner::ForOwner;
use ports::{later, refused};
use settle::is_accepted;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use steps::{Asked, Job, KIND, Said};
use yours_core::Answer;
use yours_core::access::AccessError;
use yours_core::ids::{Epoch, PersonId, VersionId};
use yours_core::operation::{NewOperation, Operation, Resume, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::Workspace;
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{AccessChange, ChangeError, Gate, LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::ports::updates::{OpenYeses, YesNotWritten};
use yours_core::serves::{AppVersion, World};
use yours_core::time::Time;
use yours_core::version::{VersionRecord, WishState};

/// All that the trials work with.
pub struct Ports {
    pub fleet: Arc<dyn Fleet>,
    pub workspace: Arc<dyn Workspace>,
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub clock: Arc<dyn Clock>,
    /// The one of the whole program, or two could work on the same wish.
    pub runner: Arc<Runner>,
}

/// How a wish stands. Don't log it: `Debug` shows what the AI wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stands {
    Trying(Box<Trying>),
    /// "This is your app now. You can go back at any time."
    Accepted,
    /// "This trial is over. The trial changed nothing in your own app."
    Ended,
}

/// All that the page shows before a yes. All but the first two come from `Checked`. Don't log it: `Debug`
/// shows what the AI wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trying {
    pub wish: VersionId,
    pub until: Time,
    pub says: String,
    pub not_noticed: Vec<NotNoticed>,
    pub not_looked_at: Vec<u8>,
    /// Each is text and not markup.
    pub cards: Vec<Card>,
    pub owner_checks: OwnerChecks,
}

/// The text is what the person reads. `why` can quote what the AI wrote, so a log gets only the kind of the
/// problem, and the owner reads only the `reason`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    /// Also for somebody else's wish.
    #[error("there is no such wish")]
    NoSuchWish,
    #[error("Your app has changed since you made this wish. Please ask again.")]
    Changed,
    /// Also while that one is only being prepared. This wish can be tried later.
    #[error("You are trying another wish. Say yes or no to it first.")]
    OtherTrial,
    #[error("We can't finish this wish. The owner of the app has to look at it.")]
    Owner { reason: ForOwner, why: String },
    #[error("One moment, we are updating. Please try again.")]
    Updating,
    /// The trial goes on.
    #[error("You saved too much with this wish. Delete something, then say yes again.")]
    TooManyRecords,
    /// Our own side is in trouble. `Trials::tidy` goes on with a start that the ledger has, and with an
    /// answer that the row has. Everything else is forgotten, so the person has to send it again.
    #[error("We can't do this right now. Please try again in a minute.")]
    Later {
        /// This may go into a log.
        kind: Kind,
        why: String,
    },
}

/// Lets people try their checked versions, and keep them or not. The program has only one of these: it
/// sees to it that each person starts one wish at a time.
pub struct Trials {
    ports: Arc<Ports>,
    builder: Arc<Builder>,
    /// Who starts which wish right now.
    starting: Mutex<BTreeMap<PersonId, VersionId>>,
}

/// While it exists, this person starts no other wish. It ends also when the caller is cancelled.
struct Claim<'a> {
    trials: &'a Trials,
    person: PersonId,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let starting = self.trials.starting.lock();
        let mut starting = starting.unwrap_or_else(PoisonError::into_inner);
        starting.remove(&self.person);
    }
}

impl Trials {
    pub fn new(ports: Ports, builder: Arc<Builder>) -> Self {
        Self {
            ports: Arc::new(ports),
            builder,
            starting: Mutex::default(),
        }
    }

    /// "Try it". It takes seconds and needs a task of its own, like `Builder::start`. A second click
    /// gives the same answer.
    pub async fn start(&self, person: &PersonId, wish: &VersionId) -> Result<Stands, Problem> {
        let record = self.own(person, wish).await?;
        let _claim = self.claim(person, wish)?;
        let is_done = match self.operation(wish).await? {
            Some(operation) => self.go_on(&operation).await?,
            None => self.begin(record).await?,
        };
        if !is_done {
            return Err(later("this wish is being prepared already"));
        }
        let (asked, epoch) = self.trial(person, wish).await?;
        self.ports.settle(&asked, epoch).await
    }

    /// Every wish whose start is written down and not done, so nobody can answer it yet. The program calls `start` for
    /// each of them, as it calls `Builder::go_on` for those of `Builder::waiting`. It asks no live database.
    pub async fn waiting(&self) -> Result<Vec<VersionId>, LedgerError> {
        let open = self.ports.ledger.open_operations().await?;
        let starts = open.iter().filter(|one| one.kind == KIND);
        // Nobody knows what one is for that can't be read. `tidy` reports it.
        let asked = starts.filter_map(|one| Asked::read(one).ok());
        Ok(asked.map(|asked| asked.wish).collect())
    }

    /// What the person tries now, for our pages. `None` also while its start is not done, because nobody
    /// can answer until then.
    pub async fn trying(&self, person: &PersonId) -> Result<Option<Trying>, Problem> {
        let row = self.ports.row(person).await?;
        let Some(trial) = row.trial_at(self.ports.clock.now()) else {
            return Ok(None);
        };
        let Some(operation) = self.operation(&trial.version).await? else {
            return Ok(None);
        };
        Ok(match Said::read(&operation)? {
            // Two people can have the same epoch.
            Said::Begun(asked, epoch) if asked.person == *person && epoch == trial.epoch => {
                Some(asked.shown(trial.until))
            }
            Said::Begun(..) | Said::Ended(_) | Said::Nothing => None,
        })
    }

    /// How this wish of this person stands, for its page. It only reads: it settles nothing, moves nobody,
    /// removes nothing and waits for nobody, so a page can ask again and again.
    ///
    /// `None`: the trial has not begun, or its start is not done, so nobody can answer yet. `Changed` and
    /// `Owner`: so it ended.
    pub async fn look(
        &self,
        person: &PersonId,
        wish: &VersionId,
    ) -> Result<Option<Stands>, Problem> {
        let record = self.own(person, wish).await?;
        let Some(operation) = self.operation(wish).await? else {
            // An update gives an accepted wish a new version, and nobody tries that one.
            return Ok(is_accepted(&record).then_some(Stands::Accepted));
        };
        match Said::read(&operation)? {
            Said::Begun(asked, epoch) => self.ports.look(&asked, epoch).await.map(Some),
            Said::Ended(reason) => Err(reason.into()),
            Said::Nothing => Ok(None),
        }
    }

    /// The first answer counts, and a yes after the time counts as none.
    pub async fn yes(&self, person: &PersonId, wish: &VersionId) -> Result<Stands, Problem> {
        let (asked, epoch) = self.trial(person, wish).await?;
        let accept = AccessChange::Accept { epoch };
        match self.ports.change(person, &accept).await {
            // If the trial is over, the row says how it ended.
            Ok(_)
            | Err(ChangeError::NotAllowed(AccessError::NoSuchTrial | AccessError::TrialOver)) => {
                self.ports.settle(&asked, epoch).await
            }
            Err(error) => Err(refused(error)),
        }
    }

    pub async fn no(&self, person: &PersonId, wish: &VersionId) -> Result<Stands, Problem> {
        let (asked, epoch) = self.trial(person, wish).await?;
        self.ports.end_trial(person, epoch).await?;
        self.ports.settle(&asked, epoch).await
    }

    /// Takes a yes back: to the main app, or to another version that they accepted. It removes
    /// nothing, so they can return.
    pub async fn go_to(&self, person: &PersonId, to: &AppVersion) -> Result<(), Problem> {
        let ports = &self.ports;
        let mut row = ports.row(person).await?;
        if let Some(epoch) = row.stored_trial().map(|trial| trial.epoch) {
            // Whoever is refused goes on with their trial.
            ports.may_go(person, to).await?;
            // The move would end it, too. But a yes can be on its way or come from another tab, and the
            // move would hide it: the row names only the version of now.
            ports.end_trial(person, epoch).await?;
            row = ports.row(person).await?;
        }
        ports
            .write_down_yes(person, row.version())
            .await
            .map_err(later)?;
        if row.version() == to {
            return Ok(());
        }
        ports.may_go(person, to).await?;
        let there = AccessChange::MoveTo(to.clone());
        let moved = ports.change(person, &there).await.map_err(refused)?;
        // An update can come between the look and the move. Then they are on a version for the old release.
        let Err(problem) = ports.may_go(person, to).await else {
            return Ok(());
        };
        // If it came after the move, it has already taken them to where they belong.
        if ports.row(person).await?.epoch() != moved.epoch() {
            return Ok(());
        }
        let back = AccessChange::MoveTo(AppVersion::Main);
        ports.change(person, &back).await.map_err(refused)?;
        Err(problem)
    }

    /// `control` calls it in the background, right after its start and then every minute. An error says that
    /// something has to wait for the next call.
    ///
    /// First it writes down each yes that the ledger doesn't know yet. While the gate is closed it does
    /// nothing else, because everybody waits. `OpenYeses` does only this first part. `control` waits for it
    /// before the first request. An update asks for it after it has closed the gate and before it reads the
    /// rows, or the update could hide such a yes.
    pub async fn tidy(&self) -> Result<(), Problem> {
        let ports = &self.ports;
        // This comes first, because it asks no machine. Each start below can wait half a minute for one.
        let mut first = self.write_down().await.map_err(later);
        let gate = ports.release.gate(&World::Live).await.map_err(later)?;
        if gate == Gate::Closed {
            return first;
        }
        // One wish in trouble does not stop the others.
        for operation in ports.ledger.open_operations().await.map_err(later)? {
            if operation.kind == KIND {
                first = first.and(self.go_on(&operation).await.map(drop));
            }
        }
        for record in ports.ledger.versions().await.map_err(later)? {
            if record.state == WishState::Trying {
                first = first.and(self.follow(&record.id).await);
            }
        }
        first
    }

    /// Lets the ledger and the machines follow the row.
    async fn follow(&self, wish: &VersionId) -> Result<(), Problem> {
        let Some(operation) = self.operation(wish).await? else {
            return Ok(());
        };
        match Said::read(&operation)? {
            Said::Begun(asked, epoch) => self.ports.settle(&asked, epoch).await.map(drop),
            // Somebody is still preparing it.
            Said::Nothing | Said::Ended(_) => Ok(()),
        }
    }

    fn claim(&self, person: &PersonId, wish: &VersionId) -> Result<Claim<'_>, Problem> {
        let starting = self.starting.lock();
        let mut starting = starting.unwrap_or_else(PoisonError::into_inner);
        match starting.get(person) {
            Some(same) if same == wish => Err(later("this wish is being prepared already")),
            Some(_) => Err(Problem::OtherTrial),
            None => {
                starting.insert(person.clone(), wish.clone());
                let person = person.clone();
                let trials = self;
                Ok(Claim { trials, person })
            }
        }
    }

    /// The record of a wish of this person. Somebody else's is none for them.
    async fn own(&self, person: &PersonId, wish: &VersionId) -> Result<VersionRecord, Problem> {
        let record = self.ports.record(wish).await?;
        if record.author != *person {
            return Err(Problem::NoSuchWish);
        }
        Ok(record)
    }

    async fn operation(&self, wish: &VersionId) -> Result<Option<Operation>, Problem> {
        let id = steps::id(wish)?;
        self.ports.ledger.operation(&id).await.map_err(later)
    }

    /// Nobody has tried this wish yet. `false`: somebody else works on it right now.
    async fn begin(&self, record: VersionRecord) -> Result<bool, Problem> {
        self.is_free(&record.author).await?;
        let asked = self.ask(record).await?;
        let new = NewOperation {
            id: steps::id(&asked.wish)?,
            kind: KIND.to_owned(),
            input: serde_json::to_value(&asked).map_err(later)?,
        };
        let job = Job::new(Arc::clone(&self.ports), asked);
        job.is_done(self.ports.runner.start(new, &job.plan()).await)
    }

    /// Ends a start that was cut off or had to wait. `false`: somebody else works on it right now.
    async fn go_on(&self, operation: &Operation) -> Result<bool, Problem> {
        let job = Job::new(Arc::clone(&self.ports), Asked::read(operation)?);
        let (id, runner) = (&operation.id, &self.ports.runner);
        job.is_done(runner.resume(id, &job.plan(), Resume::Finish).await)
    }

    /// `StartTrial` takes the place of a running trial without asking. So nobody begins to try a wish while
    /// they try another one, or while that one is being prepared.
    async fn is_free(&self, person: &PersonId) -> Result<(), Problem> {
        // These come first: when one of them is done meanwhile, the row has its trial.
        let open = self.ports.ledger.open_operations().await.map_err(later)?;
        let mut starts = open.iter().filter(|one| one.kind == KIND);
        // One that cannot be read never gets to its trial either.
        let is_theirs = |one| Asked::read(one).is_ok_and(|asked| asked.person == *person);
        if starts.any(is_theirs) {
            return Err(Problem::OtherTrial);
        }
        let row = self.ports.row(person).await?;
        match row.trial_at(self.ports.clock.now()) {
            Some(_) => Err(Problem::OtherTrial),
            None => Ok(()),
        }
    }

    /// Whoever asks for a wish that is not checked asks for one that nobody can try.
    async fn ask(&self, record: VersionRecord) -> Result<Asked, Problem> {
        // For one of these, `go_on` would build it to its end, here and now.
        let waiting = self.builder.waiting().await.map_err(later)?;
        if waiting.contains(&record.id) {
            return Err(Problem::NoSuchWish);
        }
        match self.builder.go_on(&record.id).await {
            Ok(End::Checked(checked)) => Ok(Asked::new(record, *checked)),
            Ok(End::No(_)) | Err(NotYet::NoSuchWish) => Err(Problem::NoSuchWish),
            Err(NotYet::Later { why }) => Err(Problem::Later {
                kind: "the builder can't go on",
                why,
            }),
            Err(NotYet::Ledger(error)) => Err(later(error)),
            Err(error @ NotYet::Running) => Err(Problem::Later {
                kind: "somebody else works on it",
                why: error.to_string(),
            }),
        }
    }

    /// The trial of this wish and its epoch. A wish of somebody else, or one that nobody has tried, is no
    /// wish that they could answer.
    async fn trial(&self, person: &PersonId, wish: &VersionId) -> Result<(Asked, Epoch), Problem> {
        let operation = self.operation(wish).await?.ok_or(Problem::NoSuchWish)?;
        if Asked::read(&operation)?.person != *person {
            return Err(Problem::NoSuchWish);
        }
        match Said::read(&operation)? {
            Said::Begun(asked, epoch) => Ok((*asked, epoch)),
            Said::Ended(reason) => Err(reason.into()),
            Said::Nothing => Err(later("this wish is not prepared yet")),
        }
    }
}

/// Why a wish that passed its check has ended before anybody tried it, for whoever has only the ledger. The outer
/// error: we can't know that now.
pub async fn ended(ledger: &dyn Ledger, wish: &VersionId) -> Result<Result<(), Problem>, Problem> {
    let operation = ledger.operation(&steps::id(wish)?).await.map_err(later)?;
    Ok(match operation.as_ref().map(Said::read).transpose()? {
        Some(Said::Ended(reason)) => Err(reason.into()),
        Some(Said::Nothing | Said::Begun(..)) | None => Ok(()),
    })
}

/// It reads the rows and writes only into the ledger.
impl OpenYeses for Trials {
    fn write_down(&self) -> Answer<'_, (), YesNotWritten> {
        Box::pin(async move {
            let everyone = self.ports.store.everyone(&World::Live).await;
            let everyone = everyone.map_err(YesNotWritten::NotRead)?;
            let mut first = Ok(());
            for (person, row) in &everyone {
                first = first.and(self.ports.write_down_yes(person, row.version()).await);
            }
            first.map_err(|error| YesNotWritten::NotStored {
                why: error.to_string(),
            })
        })
    }
}
