//! Naming wishes, comparing them, the factory, approving and taking back (spec 06, "Carrying it out").
//!
//! Everything that takes more than one write is an operation in the ledger. So after a crash at any moment it
//! goes on, or it is taken back, and no shared machine ever runs without an approval.

mod compare;
mod job;

use crate::alike::{self, Alike, NotNamed, Run};
use crate::approval::{self, Click, Facts, NotApproved, NotTakenBack};
use crate::factory::{self, NotNow};
use job::{Comparison, End, Job, LEAVE, Plan, Visit, Work, Yes};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use yours_core::ids::{FamilyId, OperationId, PersonId, VersionId};
use yours_core::operation::{Made, NewOperation, Resume, Runner};
use yours_core::ports::connections::{Connections, TestDatabases};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::sharing::Factory;
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::versions::Checks;
use yours_core::serves::World;
use yours_core::sharing::{Outcome, SharedWish};
use yours_core::version::{Approval, Sharing, VersionRecord};

/// How long one check may take, in seconds. After that the run is unsure (starting value).
pub const LONGEST_RUN: u64 = 120;

/// All that sharing works with.
pub struct Ports {
    pub fleet: Arc<dyn Fleet>,
    /// The same as `store` and `release` find their databases with. A new test world has none before `connect`.
    pub connections: Arc<dyn Connections>,
    pub checks: Arc<dyn Checks>,
    pub store: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub factory: Arc<dyn Factory>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// The one of the whole program.
    pub runner: Arc<Runner>,
}

/// What the runs of some wishes showed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    pub alike: Alike,
    /// Every run, also those of an earlier comparison of the same wishes.
    pub found: BTreeMap<Run, Outcome>,
}

/// One shared wish, for the owner's page.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub wish: SharedWish,
    pub version: VersionRecord,
    /// What `approval::stands` says, and not what the row says.
    pub stands: Sharing,
    /// The one of this build, also when it was taken back.
    pub approval: Option<Approval>,
}

/// The text is what the owner reads. `why` is for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error(transparent)]
    NotNamed(#[from] NotNamed),
    #[error(transparent)]
    NotApproved(#[from] NotApproved),
    #[error(transparent)]
    NotTakenBack(#[from] NotTakenBack),
    #[error(transparent)]
    NotNow(#[from] NotNow),
    #[error("only the owner of the app can do this")]
    NotAnOwner,
    #[error("there is no such wish")]
    NoSuchWish,
    /// Something else about sharing is going on, or was cut off and `tidy` has not ended it yet.
    #[error("One moment, something else is still running. Please try again.")]
    Busy,
    #[error("The app is being updated. Please try again when that is over.")]
    Updating,
    /// Our own side is in trouble. What the ledger has goes on by itself, and everything else is forgotten.
    #[error("We can't do this right now. Please try again in a minute.")]
    Later { why: String },
}

fn later(why: impl ToString) -> Problem {
    let why = why.to_string();
    Problem::Later { why }
}

/// What the calls and the steps of their operations share.
struct Tools {
    ports: Ports,
    owners: Vec<PersonId>,
    /// Those of the test worlds that the comparisons make.
    databases: TestDatabases,
}

/// Carries out what the owner decides. The program has only one of these.
///
/// Each call may be dropped at any moment. That is like a crash.
pub struct Shares {
    tools: Arc<Tools>,
    /// What runs right now. The ledger knows it only a moment later.
    running: Mutex<BTreeSet<Work>>,
}

/// While it exists, nobody else does this work. It ends also when the caller is cancelled.
struct Claim<'a> {
    shares: &'a Shares,
    work: Work,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let running = self.shares.running.lock();
        let mut running = running.unwrap_or_else(PoisonError::into_inner);
        running.remove(&self.work);
    }
}

/// A shared wish and what the ledger has about it.
struct Seen {
    wish: SharedWish,
    versions: Vec<VersionRecord>,
    approval: Option<Approval>,
}

impl Seen {
    fn current(&self) -> Option<&VersionRecord> {
        approval::current(&self.wish, &self.versions)
    }
}

impl Tools {
    fn is_owner(&self, person: &PersonId) -> bool {
        self.owners.contains(person)
    }

    /// An update is open until it is cleared up.
    async fn no_update(&self) -> Result<(), Problem> {
        let updates = self.ports.ledger.updates().await.map_err(later)?;
        if updates.iter().all(|update| update.cleared_up) {
            Ok(())
        } else {
            Err(Problem::Updating)
        }
    }

    async fn approval_of(&self, version: &VersionRecord) -> Result<Option<Approval>, Problem> {
        match &version.build {
            Some(build) => self.ports.ledger.approval(&build.hash).await.map_err(later),
            None => Ok(None),
        }
    }

    async fn seen(&self, family: &FamilyId) -> Result<Seen, Problem> {
        let ledger = &self.ports.ledger;
        let wish = ledger.shared_wish(family).await.map_err(later)?;
        let wish = wish.ok_or(Problem::NoSuchWish)?;
        let versions = ledger.versions().await.map_err(later)?;
        let approval = match approval::current(&wish, &versions) {
            Some(version) => self.approval_of(version).await?,
            None => None,
        };
        Ok(Seen {
            wish,
            versions,
            approval,
        })
    }
}

impl Shares {
    /// `owners` is the setting.
    pub fn new(ports: Ports, owners: Vec<PersonId>) -> Self {
        let databases = TestDatabases::new(ports.connections.clone());
        let tools = Tools {
            ports,
            owners,
            databases,
        };
        Self {
            tools: Arc::new(tools),
            running: Mutex::default(),
        }
    }

    /// The owner says that these wishes are alike. It runs every version against every check, picks one if it
    /// can, and makes it a candidate. It takes minutes and needs a task of its own.
    ///
    /// The same wishes in the same order again: if the answer was `NotKnown`, the runs that it named are made
    /// again, and no other. Otherwise it gives the old answer, also when the version has been picked already.
    ///
    /// Only one comparison or visit to the factory at a time: each takes the room of whole machines.
    pub async fn compare(&self, by: &PersonId, wishes: &[VersionId]) -> Result<Compared, Problem> {
        if !self.tools.is_owner(by) {
            return Err(NotNamed::NotAnOwner.into());
        }
        let _claim = self.claim(Work::Machines)?;
        self.nothing_open(&Work::Machines).await?;
        let last = self.tools.last_comparison(wishes).await?;
        let (again, found) = match last.compared {
            None => (None, BTreeMap::new()),
            Some(Compared {
                alike: Alike::NotKnown { again },
                found,
            }) => (Some(again), found),
            Some(known) => return Ok(known),
        };
        self.tools.no_update().await?;
        let named = self.tools.name(by, wishes).await?;
        let comparison = Comparison {
            by: by.clone(),
            runs: again.unwrap_or_else(|| alike::runs(&named)),
            named,
            found: found.into_iter().collect(),
        };
        let plan = Plan::Compare(comparison.clone());
        let made = self.start(last.next, plan).await?;
        comparison.compared(|run| made.get(run).cloned())
    }

    /// What the last comparison of these wishes in this order showed. `None`: there was none, or it is not
    /// over. It only reads.
    pub async fn compared(&self, wishes: &[VersionId]) -> Result<Option<Compared>, Problem> {
        let last = self.tools.last_comparison(wishes).await?;
        Ok(last.compared.filter(|_| !last.is_open))
    }

    /// The owner sends a version into the factory again. The first time, `tidy` does it. The answer says where
    /// the version stands after that.
    pub async fn inspect(&self, by: &PersonId, family: &FamilyId) -> Result<Sharing, Problem> {
        if !self.tools.is_owner(by) {
            return Err(Problem::NotAnOwner);
        }
        let _claim = self.claim(Work::Machines)?;
        self.nothing_open(&Work::Machines).await?;
        self.tools.no_update().await?;
        let seen = self.tools.seen(family).await?;
        let version = seen.current().ok_or(Problem::NoSuchWish)?;
        factory::enter(approval::stands(version, seen.approval.as_ref()))?;
        self.visit(version).await
    }

    /// After an `Ok`, everybody who uses the version comes to its shared machine with their next page.
    pub async fn approve(&self, click: &Click, family: &FamilyId) -> Result<(), Problem> {
        if !self.tools.is_owner(&click.by) {
            return Err(NotApproved::NotAnOwner.into());
        }
        let answer = Work::Answer(click.build.clone());
        let _claim = self.claim(answer.clone())?;
        self.nothing_open(&answer).await?;
        let ports = &self.tools.ports;
        // The rows of the people come first. The ledger knows of a yes before its person can leave, so whoever
        // has left meanwhile is in what we read after this.
        let everyone = ports.store.everyone(&World::Live).await.map_err(later)?;
        let seen = self.tools.seen(family).await?;
        let facts = self.facts(&seen, &everyone);
        let approval = approval::approve(click, &facts, ports.clock.now())?;
        let version = seen.current().ok_or(NotApproved::OtherBuild)?;
        let plan = Plan::Approve(Yes {
            version: version.id.clone(),
            from: version.sharing,
            approval,
        });
        self.start(self.new_id(), plan).await.map(drop)
    }

    /// One write. The version is `OwnerRefused` after it.
    pub async fn refuse(&self, click: &Click, family: &FamilyId) -> Result<(), Problem> {
        if !self.tools.is_owner(&click.by) {
            return Err(NotApproved::NotAnOwner.into());
        }
        let answer = Work::Answer(click.build.clone());
        let _claim = self.claim(answer.clone())?;
        self.nothing_open(&answer).await?;
        let seen = self.tools.seen(family).await?;
        // A no doesn't depend on who uses the version.
        approval::refuse(click, &self.facts(&seen, &[]))?;
        let version = seen.current().ok_or(NotApproved::OtherBuild)?;
        let (from, to) = (version.sharing, Sharing::OwnerRefused);
        let refused = self.tools.ports.ledger.set_sharing(&version.id, from, to);
        refused.await.map_err(later)
    }

    /// After an `Ok`, the approval has ended for good, and nobody comes to a shared machine of this build any
    /// more. The machine itself can take longer to go away: then `tidy` goes on with that. The click names the
    /// build, so this needs no family.
    pub async fn take_back(&self, click: &Click) -> Result<(), Problem> {
        if !self.tools.is_owner(&click.by) {
            return Err(NotTakenBack::NotAnOwner.into());
        }
        let answer = Work::Answer(click.build.clone());
        let _claim = self.claim(answer.clone())?;
        self.nothing_open(&answer).await?;
        let Ports { ledger, clock, .. } = &self.tools.ports;
        let approval = ledger.approval(&click.build).await.map_err(later)?;
        approval::take_back(click, &self.tools.owners, approval.as_ref())?;
        let plan = Plan::TakeBack(End {
            build: click.build.clone(),
            at: clock.now(),
        });
        let Err(problem) = self.start(self.new_id(), plan).await else {
            return Ok(());
        };
        // What is left after the end of the approval may take its time.
        match ledger.approval(&click.build).await {
            Ok(Some(approval)) if approval.taken_back.is_some() => Ok(()),
            Ok(_) | Err(_) => Err(problem),
        }
    }

    /// Every shared wish that has a current version, oldest first. It only reads.
    pub async fn all(&self) -> Result<Vec<Shown>, Problem> {
        let ledger = &self.tools.ports.ledger;
        let wishes = ledger.shared_wishes().await.map_err(later)?;
        let versions = ledger.versions().await.map_err(later)?;
        let mut all = Vec::new();
        for wish in wishes {
            let Some(version) = approval::current(&wish, &versions).cloned() else {
                continue;
            };
            let approval = self.tools.approval_of(&version).await?;
            all.push(Shown {
                stands: approval::stands(&version, approval.as_ref()),
                wish,
                version,
                approval,
            });
        }
        Ok(all)
    }

    /// `control` has to call it in the background, right after its start and then every minute. In this order:
    ///
    /// 1. It ends each operation of sharing that was cut off or had to wait.
    /// 2. A version whose row says `Shared` without an approval for its build becomes `OwnerRefused`, so that an
    ///    update doesn't offer it again.
    /// 3. It sends the oldest candidate into the factory, one in each call. Not while an update is open.
    ///
    /// Trouble with one does not stop the others. An error says that something has to wait for the next call.
    /// What another call works on right now is no trouble.
    pub async fn tidy(&self) -> Result<(), Problem> {
        let ended = self.end_open().await;
        let corrected = self.correct_rows().await;
        let sent = self.send_oldest().await;
        ended.and(corrected).and(sent)
    }

    async fn end_open(&self) -> Result<(), Problem> {
        let open = self.tools.ports.ledger.open_operations().await;
        let mut first = Ok(());
        for operation in open.map_err(later)? {
            let plan = match Plan::read(&operation) {
                Ok(Some(plan)) => plan,
                Ok(None) => continue,
                Err(problem) => {
                    first = first.and(Err(problem));
                    continue;
                }
            };
            let Ok(_claim) = self.claim(plan.work()) else {
                continue;
            };
            let job = Job::new(&self.tools, plan);
            let (runner, steps) = (&self.tools.ports.runner, job.steps());
            let resumed = runner.resume(&operation.id, &steps, Resume::Finish).await;
            match job.ended(resumed) {
                // Taken back is an end, too.
                Ok(_) | Err(Problem::Busy) => {}
                Err(problem) => first = first.and(Err(problem)),
            }
        }
        first
    }

    async fn correct_rows(&self) -> Result<(), Problem> {
        let ledger = &self.tools.ports.ledger;
        let mut first = Ok(());
        for version in ledger.versions().await.map_err(later)? {
            if version.sharing != Sharing::Shared {
                continue;
            }
            // Meanwhile nobody answers about this build.
            let _claim = match &version.build {
                Some(build) => match self.claim(Work::Answer(build.hash.clone())) {
                    Ok(claim) => Some(claim),
                    Err(_) => continue,
                },
                None => None,
            };
            first = first.and(self.correct(&version).await);
        }
        first
    }

    async fn correct(&self, version: &VersionRecord) -> Result<(), Problem> {
        let approval = self.tools.approval_of(version).await?;
        let stands = approval::stands(version, approval.as_ref());
        if stands == version.sharing {
            return Ok(());
        }
        let ledger = &self.tools.ports.ledger;
        let corrected = ledger.set_sharing(&version.id, version.sharing, stands);
        corrected.await.map_err(later)
    }

    async fn send_oldest(&self) -> Result<(), Problem> {
        let Ok(_claim) = self.claim(Work::Machines) else {
            return Ok(());
        };
        let free = self.nothing_open(&Work::Machines).await;
        match free.and(self.tools.no_update().await) {
            Ok(()) => {}
            // It is the turn of something else.
            Err(Problem::Busy | Problem::Updating) => return Ok(()),
            Err(problem) => return Err(problem),
        }
        let ledger = &self.tools.ports.ledger;
        let wishes = ledger.shared_wishes().await.map_err(later)?;
        let versions = ledger.versions().await.map_err(later)?;
        let mut current = wishes
            .iter()
            .filter_map(|wish| approval::current(wish, &versions));
        let is_next = |version: &&VersionRecord| {
            version.sharing == Sharing::Candidate && version.build.is_some()
        };
        match current.find(is_next) {
            Some(version) => self.visit(version).await.map(drop),
            None => Ok(()),
        }
    }

    /// Into the factory and out of it. The caller has the claim and has asked `factory::enter`.
    async fn visit(&self, version: &VersionRecord) -> Result<Sharing, Problem> {
        let plan = Plan::Inspect(Visit {
            version: version.id.clone(),
            family: version.family.clone(),
            from: version.sharing,
        });
        let mut made = self.start(self.new_id(), plan).await?;
        let stands = made.remove(LEAVE).unwrap_or_default();
        serde_json::from_value(stands).map_err(later)
    }

    fn facts<'a>(
        &'a self,
        seen: &'a Seen,
        everyone: &'a [(PersonId, yours_core::access::PersonAccess)],
    ) -> Facts<'a> {
        Facts {
            owners: &self.tools.owners,
            wish: &seen.wish,
            versions: &seen.versions,
            approval: seen.approval.as_ref(),
            everyone,
        }
    }

    fn new_id(&self) -> OperationId {
        OperationId::random(&*self.tools.ports.ids)
    }

    /// Carries out a new operation, and says what its steps made.
    async fn start(&self, id: OperationId, plan: Plan) -> Result<BTreeMap<String, Made>, Problem> {
        let new = NewOperation {
            id,
            kind: plan.kind().to_owned(),
            input: serde_json::to_value(&plan).map_err(later)?,
        };
        let job = Job::new(&self.tools, plan);
        let ended = self.tools.ports.runner.start(new, &job.steps()).await;
        let made = job.ended(ended)?;
        made.ok_or_else(|| job.problem("it was taken back"))
    }

    fn claim(&self, work: Work) -> Result<Claim<'_>, Problem> {
        let running = self.running.lock();
        let mut running = running.unwrap_or_else(PoisonError::into_inner);
        if running.insert(work.clone()) {
            Ok(Claim { shares: self, work })
        } else {
            Err(Problem::Busy)
        }
    }

    /// Is there an operation about the same that was cut off or has to wait?
    async fn nothing_open(&self, work: &Work) -> Result<(), Problem> {
        let open = self.tools.ports.ledger.open_operations().await;
        for operation in open.map_err(later)? {
            if Plan::read(&operation)?.is_some_and(|plan| plan.work() == *work) {
                return Err(Problem::Busy);
            }
        }
        Ok(())
    }
}
