//! What features need from each other: checking a version, rebuilding one, and watching what a
//! machine does. `apps/control` connects the two sides.

use crate::Answer;
use crate::formats::change::Change;
use crate::formats::check::{Check, Failure, FailureReason, Names, Step};
use crate::formats::class_app_v1::ExtraRef;
use crate::formats::release::{ContractName, OperationKind, OperationName};
use crate::ids::{FamilyId, Hash, MachineId, PersonId, ReleaseId, TestWorldId, VersionId};
use crate::ports::fleet::{FleetError, TestWorld};
use crate::ports::guest::{DialError, Page, PageRequest};
use crate::ports::live::StoreError;
use crate::ports::model::ModelError;
use crate::serves::AppVersion;
use crate::version::{MadeBy, WishWords};
use serde_json::Value;

pub trait Checks: Send + Sync {
    /// Runs every scene from outside the machine. An `Ok` says that the check ran, not that it
    /// passed. `wish` is the family whose check this is, also when a version inherits the check.
    /// The owner's checks of the main app have none.
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError>;
}

/// What every step did, in order. A scene stops at its first failed action, and goes on after a
/// failed expectation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRun {
    pub steps: Vec<StepRun>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepRun {
    Passed,
    /// It holds what the page showed, never what was expected.
    Failed(Failure),
    /// An earlier action of the scene failed.
    NotReached,
}

impl CheckRun {
    /// With the wish, every step must pass. A run without steps proves nothing.
    pub fn passed(&self) -> bool {
        !self.steps.is_empty() && self.steps.iter().all(|step| *step == StepRun::Passed)
    }

    /// Is the check any good? Only for a run on the version **without** the wish, before the check is
    /// frozen. If `Useful`, the check is accepted when a run with the wish has `passed`: some
    /// expectation then failed without it and passes with it.
    pub fn without_the_wish(&self, check: &Check) -> CheckWorth {
        let mut worth = CheckWorth::ProvesNothing;
        // A new page is behind a new link. What we could not reach because the link is missing, is
        // missing too. Other reasons for not reaching a step say nothing about the wish.
        let mut link_missing = false;
        let steps = check
            .scenes
            .as_slice()
            .iter()
            .flat_map(|s| s.steps.as_slice());
        for (step, run) in steps.zip(&self.steps) {
            let fails = match (step, run) {
                (_, StepRun::Failed(failure))
                    if failure.reason == FailureReason::AmbiguousTarget =>
                {
                    return CheckWorth::Ambiguous;
                }
                (Step::Do(_), StepRun::Failed(failure)) => {
                    link_missing = failure.reason == FailureReason::NotFound;
                    false
                }
                (Step::Expect(_), StepRun::Failed(_)) => true,
                (Step::Expect(_), StepRun::NotReached) => link_missing,
                (Step::Do(_), StepRun::NotReached) | (_, StepRun::Passed) => false,
            };
            if fails {
                worth = CheckWorth::Useful;
            }
        }
        worth
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckWorth {
    /// An expectation fails without the wish.
    Useful,
    /// Everything it expects is already there.
    ProvesNothing,
    /// Two things on a page fit one target. Other code does not repair that: the check needs work.
    Ambiguous,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CheckError {
    #[error("the check cannot be used: {why}")]
    BadCheck { why: String },
    #[error(transparent)]
    Visit(#[from] VisitError),
}

pub trait Rebuild: Send + Sync {
    /// Asks the AI once to build the wish again on a new parent. Counting the tries and running the
    /// check is the caller's job.
    fn rebuild<'a>(&'a self, order: &'a RebuildOrder) -> Answer<'a, Rebuilt, RebuildError>;
}

/// It has the check's names and no place for its expectations, so code cannot be written to fit
/// the test.
#[derive(Debug, Clone, PartialEq)]
pub struct RebuildOrder {
    pub version: VersionId,
    pub new_parent: AppVersion,
    pub release: ReleaseId,
    pub words: WishWords,
    pub old_change: Change,
    pub names: Names,
    /// 1 for the first try. It goes into the question, so that the reply cache cannot return the
    /// same broken answer again.
    pub try_number: u8,
    /// `None` on the first try.
    pub last_failure: Option<LastFailure>,
}

/// Why a try came to nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastFailure {
    CheckFailed(Failure),
    /// The change itself did not fit, so no check ran.
    NotUsable {
        why: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebuilt {
    pub change: Change,
    pub made_by: MadeBy,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RebuildError {
    /// The answer breaks the format, or one of its blocks does not fit. It counts as a try.
    #[error("the change cannot be used: {why}")]
    NotUsable { why: String },
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Fleet(#[from] FleetError),
}

pub trait Observations: Send + Sync {
    /// Sends one request to a machine of a test world as this person, with a pass, and returns the
    /// page together with the data operations it caused. Our data service recorded those, so the
    /// version cannot fake them. Every page GET gets a router-issued form ID. A POST's
    /// `_form_id` is checked with the same session/binding rules as the router, and the matching
    /// same-origin `Origin` is sent. The visit enforces time and response-size limits. A redirect
    /// is returned as a response, never followed here; the caller decides the next request.
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError>;

    /// A small record of this person in a test world. `Ok(None)` means that there is none.
    fn record<'a>(
        &'a self,
        world: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub page: Page,
    /// In the order in which they arrived.
    pub operations: Vec<DataOperation>,
}

/// One data operation of a version, also when it was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataOperation {
    pub contract: ContractName,
    pub operation: OperationName,
    pub kind: OperationKind,
    /// Whose data it was about.
    pub about: Vec<PersonId>,
    /// A hash of what was saved or asked for.
    pub content: Hash,
    pub allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VisitError {
    #[error("the machine is not in a test world")]
    NotATest,
    #[error(transparent)]
    Dial(#[from] DialError),
    #[error(transparent)]
    Store(#[from] StoreError),
}
