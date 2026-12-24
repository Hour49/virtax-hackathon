//! Second half of a wish: clean point, trial, yes or no.
//!
//! The person's row in the live database alone says how a wish stands. The ledger and the machines
//! follow it.

mod ports;
mod steps;
#[cfg(test)]
mod tests;

use crate::build::{Builder, End, NotNoticed, NotYet};
use ports::later;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use steps::{Asked, Job, KIND, Said};
use yours_core::ids::{Epoch, PersonId, VersionId};
use yours_core::operation::{NewOperation, Operation, Resume, Runner};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::Workspace;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::system::Clock;
use yours_core::serves::AppVersion;
use yours_core::time::Time;
use yours_core::version::VersionRecord;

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
    /// "This trial is over. Your app is as it was before."
    Ended,
}

/// All that the page shows before a yes. The last three come from `Checked`. Don't log it: `Debug` shows
/// what the AI wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trying {
    pub wish: VersionId,
    pub until: Time,
    pub says: String,
    pub not_noticed: Vec<NotNoticed>,
    pub not_looked_at: Vec<u8>,
}

/// The text is what the person reads. `why` is for the owner. It can quote what the AI wrote, so a log gets
/// only the kind of the problem.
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
    Owner { why: String },
    #[error("One moment, we are updating. Please try again.")]
    Updating,
    /// The trial goes on.
    #[error("You saved too much with this wish. Delete something, then say yes again.")]
    TooManyRecords,
    /// Our own side is in trouble. `Trials::tidy` goes on with a start that the ledger has, and with an
    /// answer that the row has. Everything else is forgotten, so the person has to send it again.
    #[error("We can't do this right now. Please try again in a minute.")]
    Later { why: String },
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
        let record = self.ports.record(wish).await?;
        if record.author != *person {
            return Err(Problem::NoSuchWish);
        }
        let _claim = self.claim(person, wish)?;
        let is_done = match self.operation(wish).await? {
            Some(operation) => self.go_on(&operation).await?,
            None => self.begin(record).await?,
        };
        if !is_done {
            return Err(later("this wish is being prepared already"));
        }
        let (asked, epoch) = self.trial(person, wish).await?;
        self.stands(&asked, epoch).await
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
            Err(NotYet::Later { why }) => Err(Problem::Later { why }),
            Err(error @ (NotYet::Running | NotYet::Ledger(_))) => Err(later(error)),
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

    /// How the wish stands, by the person's row.
    async fn stands(&self, asked: &Asked, epoch: Epoch) -> Result<Stands, Problem> {
        let row = self.ports.row(&asked.person).await?;
        let trial = row.trial_at(self.ports.clock.now());
        if let Some(trial) = trial.filter(|trial| trial.epoch == epoch) {
            return Ok(Stands::Trying(Box::new(asked.shown(trial.until))));
        }
        let uses_it = *row.version() == AppVersion::Wish(asked.wish.clone());
        Ok(if uses_it {
            Stands::Accepted
        } else {
            Stands::Ended
        })
    }
}
