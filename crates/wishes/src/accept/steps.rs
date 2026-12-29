//! "Try it" as one operation: the clean point of the checked version, and then the trial.

use super::ports::{later, refused};
use super::settle::is_accepted;
use super::{Ports, Problem, Trying};
use crate::build::{Card, Checked, NotNoticed, OwnerChecks};
use crate::owner::ForOwner;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use yours_core::Answer;
use yours_core::access::PersonAccess;
use yours_core::files::{MadeOf, NoWay, changed_by, files_of, made_of, on_the_main_app};
use yours_core::formats::change::{Change, FilePath, SourceFile};
use yours_core::formats::check::{Check, SavedCheck};
use yours_core::ids::{
    BuildHash, Epoch, Hash, OperationId, PersonId, PointId, ReleaseId, VersionId,
};
use yours_core::operation::{
    Found, Made, Operation, OperationState, Outcome, RunError, SoFar, Step, StepError, StepState,
};
use yours_core::ports::fleet::{FleetError, NewBuild};
use yours_core::ports::live::AccessChange;
use yours_core::ports::platform::PlatformError;
use yours_core::serves::{AppVersion, World};
use yours_core::time::Time;
use yours_core::version::{Build, BuiltOn, MadeBy, VersionRecord, WishState};

/// The kind of the operation.
pub(super) const KIND: &str = "try-wish";

const PUBLISH: &str = "publish";
const TRIAL: &str = "trial";

/// How long a trial lasts, in seconds. A starting value.
const LONGEST: u64 = 7 * 24 * 3600;

/// Each wish has one, so it has one trial in its life.
pub(super) fn id(wish: &VersionId) -> Result<OperationId, Problem> {
    let id = Hash::of(format!("{KIND}/{wish}").as_bytes());
    OperationId::new(id.as_str()).map_err(later)
}

/// The input of the operation: all that we need of a checked wish. The builder answers one question at a
/// time, so it is asked only once.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Asked {
    pub person: PersonId,
    pub wish: VersionId,
    /// What the person used when they made the wish.
    parent: AppVersion,
    /// The clean point of the parent. It only says which build of that one the wish was checked on.
    point: PointId,
    release: ReleaseId,
    change: Change,
    files: BTreeMap<FilePath, Hash>,
    check: Check,
    made_by: MadeBy,
    says: String,
    not_noticed: Vec<NotNoticed>,
    not_looked_at: Vec<u8>,
    /// An older start doesn't have them.
    #[serde(default)]
    cards: Vec<Card>,
    /// Older rows don't have it.
    #[serde(default)]
    owner_checks: OwnerChecks,
}

impl Asked {
    pub(super) fn new(record: VersionRecord, checked: Checked) -> Self {
        Self {
            person: record.author,
            wish: record.id,
            parent: record.parent,
            point: checked.parent,
            release: checked.release,
            change: checked.change,
            files: checked.files,
            check: checked.check,
            made_by: checked.made_by,
            says: checked.says,
            not_noticed: checked.not_noticed,
            not_looked_at: checked.not_looked_at,
            cards: checked.cards.shown,
            owner_checks: checked.owner_checks,
        }
    }

    pub(super) fn read(operation: &Operation) -> Result<Self, Problem> {
        Self::deserialize(&operation.input).map_err(later)
    }

    pub(super) fn shown(&self, until: Time) -> Trying {
        Trying {
            wish: self.wish.clone(),
            until,
            says: self.says.clone(),
            not_noticed: self.not_noticed.clone(),
            not_looked_at: self.not_looked_at.clone(),
            cards: self.cards.clone(),
            owner_checks: self.owner_checks.clone(),
        }
    }
}

/// Why a wish ends before anybody has tried it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Reason {
    Changed,
    Owner {
        /// Older rows don't have it.
        #[serde(default)]
        reason: ForOwner,
        why: String,
    },
}

impl From<Reason> for Problem {
    fn from(reason: Reason) -> Self {
        match reason {
            Reason::Changed => Self::Changed,
            Reason::Owner { reason, why } => Self::Owner { reason, why },
        }
    }
}

/// What the done operation of a wish says.
pub(super) enum Said {
    /// It is not done yet.
    Nothing,
    /// The wish has ended, and nobody has tried it.
    Ended(Reason),
    /// The trial with this epoch has begun.
    Begun(Box<Asked>, Epoch),
}

impl Said {
    pub(super) fn read(operation: &Operation) -> Result<Self, Problem> {
        if operation.state != OperationState::Done {
            return Ok(Self::Nothing);
        }
        let trial = operation.steps.iter().find(|step| step.name == TRIAL);
        let Some(StepState::Done(made)) = trial.map(|step| &step.state) else {
            return Ok(Self::Nothing);
        };
        Ok(
            match <Result<Epoch, Reason>>::deserialize(made).map_err(later)? {
                Ok(epoch) => Self::Begun(Box::new(Asked::read(operation)?), epoch),
                Err(reason) => Self::Ended(reason),
            },
        )
    }
}

/// Why a step does not get to its end.
enum Stop {
    /// The wish has ended.
    Ends(Reason),
    /// The operation stays open.
    Waits(Problem),
}

impl From<Problem> for Stop {
    fn from(problem: Problem) -> Self {
        Self::Waits(problem)
    }
}

impl From<PlatformError> for Stop {
    fn from(error: PlatformError) -> Self {
        match error {
            // Asking again would end in the same way, and until then they could not try another wish.
            PlatformError::Refused { why } => Self::Ends(Reason::Owner {
                reason: ForOwner::Refused,
                why,
            }),
            PlatformError::NotNow { .. }
            | PlatformError::Full { .. }
            | PlatformError::Gone
            | PlatformError::Unknown { .. } => Self::Waits(later(error)),
        }
    }
}

impl From<FleetError> for Stop {
    fn from(error: FleetError) -> Self {
        match error {
            // The clean point of the main app is gone.
            FleetError::NotBuilt => Self::Ends(Reason::Changed),
            FleetError::Platform(error) => error.into(),
            // This is about the main app or about us. It says nothing about the wish.
            FleetError::CannotStart { .. }
            | FleetError::Full
            | FleetError::StillStarting
            | FleetError::OtherBase
            | FleetError::Ledger(_) => Self::Waits(later(error)),
        }
    }
}

impl Stop {
    /// Why there is no machine of the main app. Nothing of any wish is in it, so a refusal is about us: virtax called
    /// its start off, say, or does not take our key.
    fn without_the_main_app(error: FleetError) -> Self {
        if matches!(error, FleetError::Platform(PlatformError::Refused { .. })) {
            return Self::Waits(later(error));
        }
        error.into()
    }
}

/// One wish at work. Its steps share it.
pub(super) struct Job {
    ports: Arc<Ports>,
    asked: Asked,
    /// Why the operation stays open. The runner keeps only a text of it.
    waits: Mutex<Option<Problem>>,
}

#[derive(Clone, Copy)]
enum Does {
    Publish,
    Trial,
}

struct TryStep {
    job: Arc<Job>,
    does: Does,
}

impl Job {
    pub(super) fn new(ports: Arc<Ports>, asked: Asked) -> Arc<Self> {
        let waits = Mutex::default();
        Arc::new(Self {
            ports,
            asked,
            waits,
        })
    }

    pub(super) fn plan(self: &Arc<Self>) -> Vec<Box<dyn Step>> {
        let step = |does| -> Box<dyn Step> {
            let job = Arc::clone(self);
            Box::new(TryStep { job, does })
        };
        [Does::Publish, Does::Trial].map(step).into()
    }

    /// The runner keeps only a text, and nobody may log that, so the log hears the kind here.
    fn wait(&self, step: &str, problem: Problem) -> StepError {
        if let Problem::Later { kind, .. } = &problem {
            let wish = &self.asked.wish;
            tracing::warn!(%wish, step, kind, "our own side is in trouble");
        }
        let why = problem.to_string();
        *self.waits.lock().unwrap_or_else(PoisonError::into_inner) = Some(problem);
        StepError::Unknown { why }
    }

    /// `false`: somebody else works on it right now.
    pub(super) fn is_done(&self, outcome: Result<Outcome, RunError>) -> Result<bool, Problem> {
        match outcome {
            Ok(Outcome::Done(_)) => Ok(true),
            Ok(Outcome::StillOpen { why, .. }) => {
                let mut waits = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
                Err(waits.take().unwrap_or_else(|| later(why)))
            }
            Err(RunError::AlreadyRunning) => Ok(false),
            // Somebody took it back by hand.
            Ok(Outcome::Undone { .. }) => Err(Problem::NoSuchWish),
            Err(
                error @ (RunError::Stopped
                | RunError::NotFound
                | RunError::SameName
                | RunError::OtherPlan
                | RunError::Ledger(_)),
            ) => Err(later(error)),
        }
    }

    async fn work(&self, does: Does, so_far: &SoFar) -> Result<Made, Problem> {
        match does {
            Does::Publish => self.done(self.publish().await).await,
            Does::Trial => {
                let published = so_far.made(PUBLISH).map(<Result<(), Reason>>::deserialize);
                match published.transpose().map_err(later)? {
                    // The wish has ended already.
                    Some(Err(reason)) => made(&Err::<Epoch, _>(reason)),
                    Some(Ok(())) | None => self.done(self.begin().await).await,
                }
            }
        }
    }

    /// What a done step says. If the wish has ended, that counts only once nothing of it is left.
    async fn done<T: Serialize>(&self, worked: Result<T, Stop>) -> Result<Made, Problem> {
        match worked {
            Ok(done) => made(&Ok::<_, Reason>(done)),
            Err(Stop::Waits(problem)) => Err(problem),
            Err(Stop::Ends(reason)) => {
                self.ports.remove(&self.asked, WishState::NotBuilt).await?;
                made(&Err::<T, _>(reason))
            }
        }
    }

    /// Is the release of the wish live, and does this row still have the version that it was built on?
    async fn is_same_app(&self, row: &PersonAccess) -> Result<bool, Problem> {
        let live = self.ports.release.live(&World::Live).await.map_err(later)?;
        Ok(live.release == self.asked.release && *row.version() == self.asked.parent)
    }

    async fn publish(&self) -> Result<(), Stop> {
        let (ports, asked) = (&self.ports, &self.asked);
        let row = ports.row(&asked.person).await?;
        if !self.is_same_app(&row).await? {
            return Err(Stop::Ends(Reason::Changed));
        }
        let made_of = self.made_of().await?;
        let on = match made_of.builds.last() {
            Some(parent) => BuiltOn::Version(parent.hash.clone()),
            None => BuiltOn::Release(asked.release.clone()),
        };
        let check = SavedCheck::from(asked.check.clone());
        let hash = BuildHash::of(&on, &asked.files, &check).map_err(later)?;
        let files = self.files(&made_of).await?;
        // An earlier run can have made a point that nobody knows.
        ports.retire(asked).await?;
        let new = NewBuild {
            version: asked.wish.clone(),
            parent: made_of.main,
            files,
        };
        let clean_point = match ports.fleet.publish(&new).await {
            Err(FleetError::CannotStart { why }) => {
                let reason = ForOwner::DoesNotStart;
                return Err(Stop::Ends(Reason::Owner { reason, why }));
            }
            published => published?,
        };
        let build = Build {
            hash,
            release: asked.release.clone(),
            change: asked.change.clone(),
            files: asked.files.clone(),
            check,
            clean_point,
            made_by: asked.made_by.clone(),
        };
        let record = ports.record(&asked.wish).await?;
        let ready = |now: &VersionRecord| {
            (!is_accepted(now)).then(|| VersionRecord {
                state: WishState::Trying,
                build: Some(build.clone()),
                ..now.clone()
            })
        };
        Ok(ports.save(record, ready).await?)
    }

    /// What the parent is made of, if it still is the build that the wish was checked on.
    async fn made_of(&self) -> Result<MadeOf, Stop> {
        let Asked {
            parent,
            point,
            release,
            ..
        } = &self.asked;
        let made_of = made_of(&*self.ports.ledger, parent, release).await;
        let made_of = made_of.map_err(|error| match error {
            NoWay::Ledger(error) => Stop::Waits(later(error)),
            NoWay::NoBase(_) => Stop::Ends(Reason::Changed),
            // An update has built the parent again. It never does that with one below it alone.
            NoWay::NotBuilt(id) if *parent == AppVersion::Wish(id.clone()) => {
                Stop::Ends(Reason::Changed)
            }
            error @ NoWay::NotBuilt(_) => {
                let (reason, why) = (ForOwner::BelowIsGone, error.to_string());
                Stop::Ends(Reason::Owner { reason, why })
            }
        })?;
        // With another build in the row, people would get files that nobody has tested together.
        if made_of.point() != point {
            return Err(Stop::Ends(Reason::Changed));
        }
        Ok(made_of)
    }

    /// All that a fresh machine of the main app has to get. The files are made again from the main app and the ledger,
    /// because the machine of another wish could say anything about its own. Those of the change have to be the ones that
    /// passed the check.
    async fn files(&self, made_of: &MadeOf) -> Result<Vec<SourceFile>, Stop> {
        let owner = |reason, why: String| Stop::Ends(Reason::Owner { reason, why });
        let lease = self.ports.fleet.workspace(&made_of.main).await;
        let lease = lease.map_err(Stop::without_the_main_app)?;
        let main = self.ports.workspace.read_all(lease.machine()).await?;
        lease.finish();
        let app = files_of(main, &made_of.builds)
            .map_err(|error| owner(ForOwner::BelowHasOtherFiles, error.to_string()))?;
        let changed = changed_by(&app, &self.asked.change, &self.asked.files);
        // Its text repeats no line of the code.
        let changed = changed.map_err(|why| {
            let why = format!("The change does not make the files that passed the check: {why}.");
            owner(ForOwner::OtherFiles, why)
        })?;
        Ok(on_the_main_app(&app, &made_of.named(), &changed))
    }

    /// The epoch of the trial. An earlier run can have begun it, and the person can have saved something in
    /// it, so that one stays.
    async fn begin(&self) -> Result<Epoch, Stop> {
        let Asked { person, wish, .. } = &self.asked;
        let mut row = self.ports.row(person).await?;
        let begun = row.stored_trial().filter(|trial| trial.version == *wish);
        if begun.is_some() {
            // An earlier run can have begun it twice, and the second trial can still be on its way.
            row = self.ports.final_row(person).await?;
        }
        if *row.version() == AppVersion::Wish(wish.clone()) {
            // They have said yes already. No trial can have the epoch of the version in use.
            return Ok(row.epoch());
        }
        if self.ports.record(wish).await?.build.is_none() {
            // An earlier run has ended the wish already, and was cut off while it removed it. The app can fit
            // again by now, but nobody could open this version.
            return Err(Stop::Ends(Reason::Changed));
        }
        let row = match row.stored_trial() {
            Some(trial) if trial.version == *wish => row,
            Some(_) | None => {
                let start = AccessChange::StartTrial {
                    version: wish.clone(),
                    until: self.ports.clock.now().plus(LONGEST),
                    copies: None,
                };
                self.ports.change(person, &start).await.map_err(refused)?
            }
        };
        let trial = row.stored_trial();
        let epoch = trial.ok_or_else(|| later("the trial did not begin"))?.epoch;
        // A trial of the old build can begin right after a switch. From here on the answer stays: every
        // switch and every move ends the trial.
        if !self.is_same_app(&row).await? {
            self.ports.end_trial(person, epoch).await?;
            return Err(Stop::Ends(Reason::Changed));
        }
        Ok(epoch)
    }

    /// Also one that is still on its way. It would begin although nothing of its version is left.
    async fn end_own_trial(&self) -> Result<(), Problem> {
        let row = self.ports.final_row(&self.asked.person).await?;
        match row.stored_trial() {
            Some(trial) if trial.version == self.asked.wish => {
                self.ports.end_trial(&self.asked.person, trial.epoch).await
            }
            Some(_) | None => Ok(()),
        }
    }
}

fn made(done: &impl Serialize) -> Result<Made, Problem> {
    serde_json::to_value(done).map_err(later)
}

impl Step for TryStep {
    fn name(&self) -> &str {
        match self.does {
            Does::Publish => PUBLISH,
            Does::Trial => TRIAL,
        }
    }

    /// Whatever goes wrong, the operation stays open. After `Failed` it would be undone, and the reason
    /// forgotten.
    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(async move {
            let worked = self.job.work(self.does, so_far).await;
            worked.map_err(|problem| self.job.wait(self.name(), problem))
        })
    }

    /// Both can run twice: `publish` first removes what an earlier run left, and `trial` keeps what the row
    /// already shows.
    fn look<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async { Ok(Found::RunAgain) })
    }

    fn undo<'a>(&'a self, _: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async {
            let Job { ports, asked, .. } = &*self.job;
            let undone = match self.does {
                Does::Publish => ports.remove(asked, WishState::NotBuilt).await,
                Does::Trial => self.job.end_own_trial().await,
            };
            undone.map_err(|problem| self.job.wait(self.name(), problem))
        })
    }
}
