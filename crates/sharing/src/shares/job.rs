//! The operations of sharing: what each one is about, and its steps.
//!
//! Every step may run twice, so after a crash it just runs again.

use super::{Problem, Tools, later};
use crate::alike::Run;
use crate::approval::NotTakenBack;
use crate::factory::{self, NotNow};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use yours_core::Answer;
use yours_core::ids::{BuildHash, FamilyId, PersonId, VersionId};
use yours_core::operation::{
    Found, Made, Operation, Outcome as Ended, RunError, SoFar, Step, StepError,
};
use yours_core::ports::fleet::Retire;
use yours_core::ports::ledger::LedgerError;
use yours_core::sharing::{FactoryReport, NamedWish, Outcome};
use yours_core::time::Time;
use yours_core::version::{Approval, Sharing, VersionRecord};

const COMPARE: &str = "share-compare";
const INSPECT: &str = "share-inspect";
const APPROVE: &str = "share-approve";
const TAKE_BACK: &str = "share-take-back";

const REPORT: &str = "report";
/// It makes the state in which the version left the factory.
pub(super) const LEAVE: &str = "leave";

/// The input of an operation. With it, the steps can be made again after a crash.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Plan {
    Compare(Comparison),
    Inspect(Visit),
    Approve(Yes),
    TakeBack(End),
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Comparison {
    pub by: PersonId,
    pub named: Vec<NamedWish>,
    /// The runs to make, in this order.
    pub runs: Vec<Run>,
    /// What an earlier comparison of the same wishes found.
    pub found: Vec<(Run, Outcome)>,
}

/// A version in the factory.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Visit {
    pub version: VersionId,
    pub family: FamilyId,
    pub from: Sharing,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Yes {
    pub version: VersionId,
    pub from: Sharing,
    pub approval: Approval,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct End {
    pub build: BuildHash,
    pub at: Time,
}

/// Of each of these, only one runs at a time.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Work {
    /// Whatever takes the room of whole machines.
    Machines,
    /// An answer of the owner about this build.
    Answer(BuildHash),
}

impl Plan {
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Self::Compare(_) => COMPARE,
            Self::Inspect(_) => INSPECT,
            Self::Approve(_) => APPROVE,
            Self::TakeBack(_) => TAKE_BACK,
        }
    }

    /// `None`: it is an operation of another part of the program.
    pub(super) fn read(operation: &Operation) -> Result<Option<Self>, Problem> {
        if ![COMPARE, INSPECT, APPROVE, TAKE_BACK].contains(&operation.kind.as_str()) {
            return Ok(None);
        }
        Self::deserialize(&operation.input).map(Some).map_err(later)
    }

    pub(super) fn work(&self) -> Work {
        match self {
            Self::Compare(_) | Self::Inspect(_) => Work::Machines,
            Self::Approve(yes) => Work::Answer(yes.approval.build.clone()),
            Self::TakeBack(end) => Work::Answer(end.build.clone()),
        }
    }
}

/// Why a step does not get to its end.
pub(super) enum Stop {
    /// The operation is taken back.
    Fails(Problem),
    /// It stays open, and `tidy` goes on with it.
    Waits(Problem),
}

impl From<LedgerError> for Stop {
    fn from(error: LedgerError) -> Self {
        Self::Waits(later(error))
    }
}

/// `false`: the row is gone, or somebody else has changed the state meanwhile.
fn has_changed(set: Result<(), LedgerError>) -> Result<bool, LedgerError> {
    match set {
        Ok(()) => Ok(true),
        Err(LedgerError::Missing | LedgerError::Changed) => Ok(false),
        Err(
            error @ (LedgerError::AlreadyThere
            | LedgerError::Damaged { .. }
            | LedgerError::Failed { .. }),
        ) => Err(error),
    }
}

/// One operation at work. Its steps share it.
pub(super) struct Job {
    tools: Arc<Tools>,
    plan: Plan,
    /// Why it did not get to its end. The runner keeps only a text of it.
    problem: Mutex<Option<Problem>>,
}

#[derive(Clone)]
enum Does {
    Run(Run),
    Pick(Comparison),
    Enter(Visit),
    Report(Visit),
    Leave(Visit),
    Approve(Approval),
    Share(Yes),
    /// The approval ends. From here on it only goes forward.
    End(End),
    /// No row says "shared" any more.
    Refuse(BuildHash),
    RemoveMachines(BuildHash),
}

struct Act {
    job: Arc<Job>,
    name: String,
    does: Does,
}

impl Job {
    pub(super) fn new(tools: &Arc<Tools>, plan: Plan) -> Arc<Self> {
        Arc::new(Self {
            tools: Arc::clone(tools),
            plan,
            problem: Mutex::default(),
        })
    }

    pub(super) fn steps(self: &Arc<Self>) -> Vec<Box<dyn Step>> {
        let named = |name: &str, does| (name.to_owned(), does);
        let steps = match self.plan.clone() {
            Plan::Compare(comparison) => {
                let runs = comparison.runs.clone().into_iter().enumerate();
                let runs = runs.map(|(at, run)| (Comparison::step(at), Does::Run(run)));
                let pick = named("pick", Does::Pick(comparison));
                runs.chain([pick]).collect()
            }
            Plan::Inspect(visit) => vec![
                named("enter", Does::Enter(visit.clone())),
                named(REPORT, Does::Report(visit.clone())),
                named(LEAVE, Does::Leave(visit)),
            ],
            // The approval comes first: a row that says "shared" without one would count as refused.
            Plan::Approve(yes) => vec![
                named("approve", Does::Approve(yes.approval.clone())),
                named("share", Does::Share(yes)),
            ],
            Plan::TakeBack(end) => vec![
                named("end", Does::End(end.clone())),
                named("refuse", Does::Refuse(end.build.clone())),
                named("remove-machines", Does::RemoveMachines(end.build)),
            ],
        };
        let step = |(name, does)| -> Box<dyn Step> {
            let job = Arc::clone(self);
            Box::new(Act { job, name, does })
        };
        steps.into_iter().map(step).collect()
    }

    /// Why it did not get to its end, or else this.
    pub(super) fn problem(&self, otherwise: impl ToString) -> Problem {
        let mut problem = self.problem.lock().unwrap_or_else(PoisonError::into_inner);
        problem.take().unwrap_or_else(|| later(otherwise))
    }

    /// What its steps made. `None`: it was taken back.
    pub(super) fn ended(
        &self,
        ended: Result<Ended, RunError>,
    ) -> Result<Option<BTreeMap<String, Made>>, Problem> {
        match ended {
            Ok(Ended::Done(made)) => Ok(Some(made)),
            Ok(Ended::Undone { .. }) => Ok(None),
            Ok(Ended::StillOpen { why, .. }) => Err(self.problem(why)),
            Err(RunError::AlreadyRunning) => Err(Problem::Busy),
            Err(
                error @ (RunError::Stopped
                | RunError::NotFound
                | RunError::SameName
                | RunError::OtherPlan
                | RunError::Ledger(_)),
            ) => Err(later(error)),
        }
    }

    fn stop(&self, stop: Stop) -> StepError {
        let (problem, has_failed) = match stop {
            Stop::Fails(problem) => (problem, true),
            Stop::Waits(problem) => (problem, false),
        };
        let why = problem.to_string();
        *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = Some(problem);
        if has_failed {
            StepError::Failed { why }
        } else {
            StepError::Unknown { why }
        }
    }

    async fn work(&self, does: &Does, so_far: &SoFar) -> Result<Made, Stop> {
        let (tools, ledger) = (&self.tools, &self.tools.ports.ledger);
        match does {
            Does::Run(run) => return made(&tools.run(run).await?),
            Does::Pick(comparison) => tools.pick(comparison, so_far).await?,
            Does::Enter(visit) => {
                let to = Sharing::InFactory;
                let entered = ledger.set_sharing(&visit.version, visit.from, to).await;
                changed_or_fails(entered)?;
            }
            Does::Report(visit) => return made(&tools.report(visit).await?),
            Does::Leave(visit) => return made(&tools.leave(visit, so_far).await?),
            Does::Approve(approval) => ledger.approve(approval).await?,
            Does::Share(yes) => {
                let to = Sharing::Shared;
                changed_or_fails(ledger.set_sharing(&yes.version, yes.from, to).await)?;
            }
            Does::End(end) => match ledger.take_back(&end.build, end.at).await {
                Err(LedgerError::Missing) => {
                    return Err(Stop::Fails(NotTakenBack::NotApproved.into()));
                }
                ended => ended?,
            },
            Does::Refuse(build) => {
                let (from, to) = (Sharing::Shared, Sharing::OwnerRefused);
                for version in tools.with_build(build).await? {
                    if version.sharing == from {
                        // If somebody else has changed it, it is not shared either.
                        has_changed(ledger.set_sharing(&version.id, from, to).await)?;
                    }
                }
            }
            Does::RemoveMachines(build) => {
                for version in tools.with_build(build).await? {
                    let machines = Retire::Machines(version.id);
                    let removed = tools.ports.fleet.retire(&machines).await;
                    removed.map_err(|error| Stop::Waits(later(error)))?;
                }
            }
        }
        Ok(Made::Null)
    }

    async fn take_back(&self, does: &Does) -> Result<(), Stop> {
        let Tools { ports, .. } = &*self.tools;
        match does {
            Does::Enter(Visit { version, from, .. }) => {
                let back = ports.ledger.set_sharing(version, Sharing::InFactory, *from);
                has_changed(back.await)?;
            }
            Does::Share(Yes { version, from, .. }) => {
                let back = ports.ledger.set_sharing(version, Sharing::Shared, *from);
                has_changed(back.await)?;
            }
            Does::Approve(approval) => {
                let ended = ports.ledger.take_back(&approval.build, ports.clock.now());
                has_changed(ended.await)?;
            }
            // They leave nothing that counts by itself, or are never taken back.
            Does::Run(_)
            | Does::Pick(_)
            | Does::Report(_)
            | Does::Leave(_)
            | Does::End(_)
            | Does::Refuse(_)
            | Does::RemoveMachines(_) => {}
        }
        Ok(())
    }
}

/// Somebody else has changed the version since the look, so nothing of the operation may count.
fn changed_or_fails(set: Result<(), LedgerError>) -> Result<(), Stop> {
    if has_changed(set)? {
        Ok(())
    } else {
        Err(Stop::Fails(later("the version has changed meanwhile")))
    }
}

fn made(what: &impl Serialize) -> Result<Made, Stop> {
    serde_json::to_value(what).map_err(|error| Stop::Waits(later(error)))
}

impl Tools {
    async fn with_build(&self, build: &BuildHash) -> Result<Vec<VersionRecord>, Stop> {
        let mut versions = self.ports.ledger.versions().await?;
        versions.retain(|version| {
            let its = version.build.as_ref();
            its.is_some_and(|its| its.hash == *build)
        });
        Ok(versions)
    }

    async fn report(&self, visit: &Visit) -> Result<FactoryReport, Stop> {
        let version = self.ports.ledger.version(&visit.version).await?;
        let version = version.filter(|version| version.build.is_some());
        let version = version.ok_or(Stop::Fails(Problem::NoSuchWish))?;
        let report = self.ports.factory.inspect(&version).await;
        let report = report.map_err(|error| Stop::Waits(later(error)))?;
        let is_of_it = version
            .build
            .is_some_and(|build| build.hash == report.build);
        if !is_of_it {
            // It says nothing about this one.
            return Err(Stop::Waits(later(
                "the factory's report is about another build",
            )));
        }
        Ok(report)
    }

    async fn leave(&self, visit: &Visit, so_far: &SoFar) -> Result<Sharing, Stop> {
        let report = so_far.made(REPORT).map(FactoryReport::deserialize);
        let report = report.ok_or_else(|| Stop::Waits(later("there is no report")))?;
        let report = report.map_err(|error| Stop::Waits(later(error)))?;
        let ledger = &self.ports.ledger;
        let version = ledger.version(&visit.version).await?;
        let version = version.ok_or(Stop::Fails(Problem::NoSuchWish))?;
        let to = match factory::leave(&version, &report) {
            Ok(to) => to,
            // An earlier run of this step has let it out already.
            Err(NotNow::WrongState(state)) => return Ok(state),
            Err(error @ NotNow::OtherBuild) => return Err(Stop::Fails(error.into())),
        };
        // The owner is asked only when the report is there.
        ledger.set_factory_report(&visit.family, &report).await?;
        let from = Sharing::InFactory;
        ledger.set_sharing(&visit.version, from, to).await?;
        Ok(to)
    }
}

impl Step for Act {
    fn name(&self) -> &str {
        &self.name
    }

    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(async move {
            let worked = self.job.work(&self.does, so_far).await;
            worked.map_err(|stop| self.job.stop(stop))
        })
    }

    fn look<'a>(&'a self, _: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async {
            let Does::End(End { build, .. }) = &self.does else {
                return Ok(Found::RunAgain);
            };
            // The ledger takes the calls in order, so an earlier one has landed before this look, or never
            // does.
            match self.job.tools.ports.ledger.approval(build).await {
                Ok(Some(approval)) if approval.taken_back.is_some() => Ok(Found::Done(Made::Null)),
                Ok(_) => Ok(Found::Never),
                Err(error) => Err(self.job.stop(error.into())),
            }
        })
    }

    fn undo<'a>(&'a self, _: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async {
            let undone = self.job.take_back(&self.does).await;
            undone.map_err(|stop| self.job.stop(stop))
        })
    }

    fn is_point_of_no_return(&self) -> bool {
        matches!(self.does, Does::End(_))
    }
}
