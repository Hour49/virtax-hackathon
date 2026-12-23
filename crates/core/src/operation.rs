//! Carries out work step by step, so that a crash at any moment leaves nothing half done.
//!
//! The plan is in the ledger before the first step. Each step is marked as started before it acts
//! and as done after it. After a crash the ledger therefore says how far we came, and the one step
//! that was started is looked up instead of being repeated blindly.
//!
//! Dropping the future of `Runner::start` or `Runner::resume` is the same as a crash: the operation
//! stays open, and `resume` ends it later.

use crate::Answer;
use crate::ids::OperationId;
use crate::ports::ledger::{LedgerError, OperationLog};
use crate::ports::platform::{PlatformError, Tag};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

/// One operation as the ledger keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operation {
    pub id: OperationId,
    /// What it does, such as `make-fork`. With `input` it is enough to build the steps again after
    /// a crash.
    pub kind: String,
    pub input: Value,
    pub steps: Vec<PlannedStep>,
    pub state: OperationState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannedStep {
    /// Unique in its operation.
    pub name: String,
    pub state: StepState,
}

/// What a step made, such as the ID of a disk. Later steps and the undo read it.
pub type Made = Value;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Waiting,
    /// It may have happened, or not.
    Started,
    Done(Made),
    Undone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationState {
    Open,
    /// It is being undone, and never goes forward again.
    Undoing,
    Done,
    /// Something of it can still show up late. Whatever carries the tag of an undone operation is
    /// removed by the regular cleanup.
    Undone,
}

/// One step of a plan. It finds its earlier results in `SoFar`, never in fields that a crash loses.
pub trait Step: Send + Sync {
    fn name(&self) -> &str;

    /// Does the work. Everything it creates carries `so_far.tag`.
    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError>;

    /// Did it happen? Asked when a call gave no answer, or after a crash.
    fn look<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Found, StepError>;

    /// Takes the step back. `made` is `None` if we don't know whether it happened: then it removes
    /// what carries the tag. Doing it twice, or for nothing, is a success.
    fn undo<'a>(&'a self, so_far: &'a SoFar, made: Option<&'a Made>) -> Answer<'a, (), StepError>;

    /// Once this step is done, the operation is only ever finished, never undone. While we don't
    /// know whether it is done, the operation waits: only `Found::Done` or `Found::Never` end that.
    /// So `look` must be able to give one of them, for example by waiting for the same lock.
    fn is_point_of_no_return(&self) -> bool {
        false
    }
}

/// What a step gets to work with.
#[derive(Debug, Clone, PartialEq)]
pub struct SoFar {
    pub tag: Tag,
    made: BTreeMap<String, Made>,
}

impl SoFar {
    /// What the earlier step with this name made.
    pub fn made(&self, step: &str) -> Option<&Made> {
        self.made.get(step)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Done(Made),
    /// It did not happen, and it cannot happen any more. A call that is still on its way must be
    /// ruled out. Only this lets an operation go back from its point of no return.
    Never,
    /// We see nothing of it, and running it again does no harm even if it still happens.
    RunAgain,
    /// Anything else. An empty list is not proof.
    Unsure,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StepError {
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error("{why}")]
    Failed { why: String },
    /// It may have happened.
    #[error("no answer: {why}")]
    Unknown { why: String },
}

impl StepError {
    fn may_have_happened(&self) -> bool {
        matches!(
            self,
            Self::Unknown { .. } | Self::Platform(PlatformError::Unknown { .. })
        )
    }
}

/// How an operation ended for now.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Every step is done. Here is what each of them made.
    Done(BTreeMap<String, Made>),
    /// Every step is taken back. `why` is `None` if that was decided before a restart, or asked for.
    Undone { why: Option<StepError> },
    /// It cannot go on now, in either direction. Resume it later.
    StillOpen { step: String, why: StepError },
}

/// What to do with an operation that was interrupted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resume {
    Finish,
    /// Take it back, unless its point of no return is behind it. Then it is finished.
    Undo,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RunError {
    /// A hook said so. The ledger is as a crash at this moment would leave it.
    #[error("stopped by a hook")]
    Stopped,
    #[error("the operation is running already")]
    AlreadyRunning,
    #[error("there is no such operation")]
    NotFound,
    #[error("two steps have the same name")]
    SameName,
    #[error("the steps are not the ones in the ledger")]
    OtherPlan,
    #[error(transparent)]
    Ledger(#[from] LedgerError),
}

/// Called around every step. Tests stop here to play a crash.
pub trait Hook: Send + Sync {
    fn at(&self, moment: &Moment<'_>) -> Go;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    On,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment<'a> {
    pub operation: &'a OperationId,
    pub step: &'a str,
    pub when: When,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    /// The ledger says nothing about the step yet.
    Before,
    /// The ledger says "started", and the step has not acted.
    Started,
    /// The step has acted, and the ledger does not know.
    Acted,
    /// The ledger says "done".
    Recorded,
    BeforeUndo,
    UndoActed,
    UndoRecorded,
}

/// The hook of the real program.
#[derive(Debug, Clone, Copy)]
pub struct NoHook;

impl Hook for NoHook {
    fn at(&self, _: &Moment<'_>) -> Go {
        Go::On
    }
}

/// What to carry out.
#[derive(Debug, Clone, PartialEq)]
pub struct NewOperation {
    pub id: OperationId,
    pub kind: String,
    pub input: Value,
}

/// Runs operations. Use one for the whole program: it keeps the regular cleanup from resuming an
/// operation that is still running.
pub struct Runner {
    log: Arc<dyn OperationLog>,
    hook: Arc<dyn Hook>,
    running: Mutex<BTreeSet<OperationId>>,
}

impl Runner {
    pub fn new(log: Arc<dyn OperationLog>, hook: Arc<dyn Hook>) -> Self {
        Self {
            log,
            hook,
            running: Mutex::new(BTreeSet::new()),
        }
    }

    /// Writes the plan, then carries it out. A step that fails has everything taken back.
    pub async fn start(
        &self,
        new: NewOperation,
        steps: &[Box<dyn Step>],
    ) -> Result<Outcome, RunError> {
        let names: BTreeSet<&str> = steps.iter().map(|step| step.name()).collect();
        if names.len() != steps.len() {
            return Err(RunError::SameName);
        }
        let _claim = self.claim(&new.id)?;
        let operation = Operation {
            id: new.id,
            kind: new.kind,
            input: new.input,
            steps: steps
                .iter()
                .map(|step| PlannedStep {
                    name: step.name().to_owned(),
                    state: StepState::Waiting,
                })
                .collect(),
            state: OperationState::Open,
        };
        self.log.add_operation(&operation).await?;
        self.run(operation, steps).finish().await
    }

    /// Goes on with an operation after a crash, or after `Outcome::StillOpen`.
    pub async fn resume(
        &self,
        id: &OperationId,
        steps: &[Box<dyn Step>],
        how: Resume,
    ) -> Result<Outcome, RunError> {
        let _claim = self.claim(id)?;
        let operation = self.log.operation(id).await?.ok_or(RunError::NotFound)?;
        let planned = operation.steps.iter().map(|step| step.name.as_str());
        if !planned.eq(steps.iter().map(|step| step.name())) {
            return Err(RunError::OtherPlan);
        }
        let state = operation.state;
        let mut run = self.run(operation, steps);
        match state {
            OperationState::Done => Ok(Outcome::Done(run.made())),
            OperationState::Undone => Ok(Outcome::Undone { why: None }),
            OperationState::Undoing => run.undo(None).await,
            OperationState::Open => match how {
                Resume::Finish => run.finish().await,
                Resume::Undo => run.go_back().await,
            },
        }
    }

    fn run<'a>(&'a self, operation: Operation, steps: &'a [Box<dyn Step>]) -> Run<'a> {
        Run {
            runner: self,
            steps,
            operation,
        }
    }

    fn claim(&self, id: &OperationId) -> Result<Claim<'_>, RunError> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running.insert(id.clone()) {
            Ok(Claim {
                runner: self,
                id: id.clone(),
            })
        } else {
            Err(RunError::AlreadyRunning)
        }
    }
}

/// While it exists, nobody else runs this operation. It ends also when the caller is cancelled.
struct Claim<'a> {
    runner: &'a Runner,
    id: OperationId,
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.runner
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.id);
    }
}

/// One operation on its way. `operation` always says the same as the ledger.
struct Run<'a> {
    runner: &'a Runner,
    steps: &'a [Box<dyn Step>],
    operation: Operation,
}

/// What came of trying to get one step done.
enum Tried {
    Done(Made),
    /// It did not happen, or not completely. Undo can take it back.
    Failed(StepError),
    /// We could not find out whether it happened.
    Unsure(StepError),
    /// The same, and we have looked already in an earlier run.
    StillUnsure,
}

impl<'a> Run<'a> {
    async fn finish(&mut self) -> Result<Outcome, RunError> {
        let steps = self.steps;
        for (index, step) in steps.iter().enumerate() {
            let state = self.state(index);
            let tried = match state {
                StepState::Done(_) => continue,
                StepState::Started => self.look_first(index, step.as_ref()).await?,
                StepState::Waiting | StepState::Undone => {
                    self.hook(step.as_ref(), When::Before)?;
                    self.record(index, StepState::Started).await?;
                    self.act(index, step.as_ref()).await?
                }
            };
            match tried {
                Tried::Done(made) => {
                    self.hook(step.as_ref(), When::Acted)?;
                    self.record(index, StepState::Done(made)).await?;
                    self.hook(step.as_ref(), When::Recorded)?;
                }
                Tried::Failed(why) if self.can_go_back() => return self.undo(Some(why)).await,
                Tried::StillUnsure if self.can_go_back() && !step.is_point_of_no_return() => {
                    return self.undo(None).await;
                }
                Tried::Failed(why) | Tried::Unsure(why) => {
                    return Ok(still_open(step.as_ref(), why));
                }
                Tried::StillUnsure => return Ok(still_open(step.as_ref(), unsure())),
            }
        }
        self.set_state(OperationState::Done).await?;
        Ok(Outcome::Done(self.made()))
    }

    /// Runs the step. Without a clear answer, it looks once.
    async fn act(&self, index: usize, step: &dyn Step) -> Result<Tried, RunError> {
        self.hook(step, When::Started)?;
        let so_far = self.so_far(index);
        Ok(match step.run(&so_far).await {
            Ok(made) => Tried::Done(made),
            Err(why) if why.may_have_happened() => match step.look(&so_far).await {
                Ok(Found::Done(made)) => Tried::Done(made),
                Ok(Found::Never | Found::RunAgain | Found::Unsure) | Err(_) => Tried::Unsure(why),
            },
            Err(why) => Tried::Failed(why),
        })
    }

    /// For a step that was started in an earlier run.
    async fn look_first(&self, index: usize, step: &dyn Step) -> Result<Tried, RunError> {
        match step.look(&self.so_far(index)).await {
            Ok(Found::Done(made)) => Ok(Tried::Done(made)),
            Ok(Found::Never) => self.act(index, step).await,
            // If the second run of a point of no return failed, that would say nothing about the
            // first, and we would go back although it may have happened.
            Ok(Found::RunAgain) if !step.is_point_of_no_return() => self.act(index, step).await,
            Ok(Found::RunAgain | Found::Unsure) => Ok(Tried::StillUnsure),
            Err(why) => Ok(Tried::Unsure(why)),
        }
    }

    /// Takes the operation back, if that is still possible. If the point of no return was started,
    /// only looking can tell on which side of it we are.
    async fn go_back(&mut self) -> Result<Outcome, RunError> {
        let steps = self.steps;
        for (index, step) in steps.iter().enumerate() {
            if !step.is_point_of_no_return() || self.state(index) != StepState::Started {
                continue;
            }
            match step.look(&self.so_far(index)).await {
                Ok(Found::Done(made)) => self.record(index, StepState::Done(made)).await?,
                Ok(Found::Never) => {}
                Ok(Found::RunAgain | Found::Unsure) => {
                    return Ok(still_open(step.as_ref(), unsure()));
                }
                Err(why) => return Ok(still_open(step.as_ref(), why)),
            }
        }
        if self.can_go_back() {
            self.undo(None).await
        } else {
            self.finish().await
        }
    }

    /// Takes back every step that was started or done, the last one first.
    async fn undo(&mut self, why: Option<StepError>) -> Result<Outcome, RunError> {
        if self.operation.state != OperationState::Undoing {
            self.set_state(OperationState::Undoing).await?;
        }
        let steps = self.steps;
        for (index, step) in steps.iter().enumerate().rev() {
            let made = match self.state(index) {
                StepState::Waiting | StepState::Undone => continue,
                StepState::Started => None,
                StepState::Done(made) => Some(made),
            };
            self.hook(step.as_ref(), When::BeforeUndo)?;
            if let Err(why) = step.undo(&self.so_far(index), made.as_ref()).await {
                return Ok(still_open(step.as_ref(), why));
            }
            self.hook(step.as_ref(), When::UndoActed)?;
            self.record(index, StepState::Undone).await?;
            self.hook(step.as_ref(), When::UndoRecorded)?;
        }
        self.set_state(OperationState::Undone).await?;
        Ok(Outcome::Undone { why })
    }

    fn can_go_back(&self) -> bool {
        !self
            .steps
            .iter()
            .zip(&self.operation.steps)
            .any(|(step, planned)| {
                step.is_point_of_no_return() && matches!(planned.state, StepState::Done(_))
            })
    }

    fn state(&self, index: usize) -> StepState {
        // The plan has as many steps as `steps`: `start` made it so, and `resume` checked it.
        self.operation
            .steps
            .get(index)
            .map_or(StepState::Waiting, |step| step.state.clone())
    }

    fn made(&self) -> BTreeMap<String, Made> {
        let steps = self.operation.steps.iter();
        steps
            .filter_map(|step| match &step.state {
                StepState::Done(made) => Some((step.name.clone(), made.clone())),
                StepState::Waiting | StepState::Started | StepState::Undone => None,
            })
            .collect()
    }

    fn so_far(&self, step: usize) -> SoFar {
        SoFar {
            tag: Tag {
                operation: self.operation.id.clone(),
                step,
            },
            made: self.made(),
        }
    }

    fn hook(&self, step: &dyn Step, when: When) -> Result<(), RunError> {
        let moment = Moment {
            operation: &self.operation.id,
            step: step.name(),
            when,
        };
        match self.runner.hook.at(&moment) {
            Go::On => Ok(()),
            Go::Stop => Err(RunError::Stopped),
        }
    }

    async fn record(&mut self, index: usize, state: StepState) -> Result<(), RunError> {
        let log = &self.runner.log;
        log.set_step(&self.operation.id, index, &state).await?;
        if let Some(step) = self.operation.steps.get_mut(index) {
            step.state = state;
        }
        Ok(())
    }

    async fn set_state(&mut self, state: OperationState) -> Result<(), RunError> {
        let log = &self.runner.log;
        log.set_state(&self.operation.id, state).await?;
        self.operation.state = state;
        Ok(())
    }
}

fn still_open(step: &dyn Step, why: StepError) -> Outcome {
    Outcome::StillOpen {
        step: step.name().to_owned(),
        why,
    }
}

fn unsure() -> StepError {
    StepError::Unknown {
        why: "we looked and could not tell".to_owned(),
    }
}
