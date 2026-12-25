//! What features need from each other: checking a version, rebuilding one, and watching what a
//! machine does. `apps/control` connects the two sides.

use crate::Answer;
use crate::formats::change::Change;
use crate::formats::check::{Check, Failure, FailureReason, Names, Step};
use crate::formats::class_app_v1::ExtraRef;
use crate::formats::release::{ContractName, FieldName, OperationKind, OperationName};
use crate::ids::{
    ClassId, FamilyId, FormId, Hash, MachineId, PersonId, ReleaseId, TestWorldId, VersionId,
};
use crate::ports::fleet::{FleetError, TestWorld};
use crate::ports::guest::{DialError, Page, PageRequest};
use crate::ports::live::StoreError;
use crate::ports::model::ModelError;
use crate::serves::AppVersion;
use crate::version::{MadeBy, WishWords};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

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
    /// With the wish, every step of its check must pass. A run with another number of steps was cut off, or
    /// is of another check, and proves nothing.
    pub fn passed(&self, check: &Check) -> bool {
        self.steps.len() == check.count_steps()
            && self.steps.iter().all(|step| *step == StepRun::Passed)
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
    /// A link has the text that an earlier step had to type, and on this page the field is a list or a
    /// box, say. Without the wish, the check is bad. With it, the change built the field so, and another
    /// one can repair that.
    #[error("the check cannot be used on this page: {why}")]
    NotTyped { why: String },
    /// Something of ours failed before anybody opened a page, so no version can have caused it. The comparison
    /// says this if it can't learn who is in the school.
    #[error(transparent)]
    NotBegun(StoreError),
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
    /// The version as it runs now. The family of the wish is in its row, and the new one has no row yet.
    pub version: VersionId,
    pub new_parent: AppVersion,
    pub release: ReleaseId,
    pub words: WishWords,
    pub old_change: Change,
    pub names: Names,
    /// 1 for the first try. It goes into the question, so that the reply cache cannot return the
    /// same broken answer again.
    pub try_number: u8,
    /// `None` on the first try, also after a merge that did not fit: the old change was right, for the older
    /// release. On a later one too, if all tries before it ended without an answer (`NoBuild::NoAnswer`).
    pub last_failure: Option<LastFailure>,
}

/// What the AI hears about `CheckError::NotTyped`, from the first build and from an update. The words of the
/// check runner would tell what the check does.
pub const TEXT_FIELD: &str = "A field in which people type has to be a text field, and not a list, a box or a \
                              group of radio buttons.";

/// Why a try came to nothing. The AI reads it before the next one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LastFailure {
    /// From an update, it has no text of a page and no query in the path: the check ran in a copy of the
    /// live data.
    CheckFailed(Failure),
    /// The change itself did not fit, so no check ran.
    NotUsable { why: String },
    /// Its own check passed, and something else did not: the checks of its parent, the owner's checks, or
    /// the comparison with the old release. It names the page and what kind of thing differs. It has no
    /// text from a page, because that can be about a real person. Or its check doesn't fit the labels of the
    /// new release, so nothing was built.
    OtherTest { why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rebuilt {
    /// It fits the files of the new parent. Whoever asked makes the new files from it (`crate::files`), so nobody
    /// can publish a file that the change does not make.
    pub change: Change,
    pub made_by: MadeBy,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RebuildError {
    /// The answer breaks the format, or one of its blocks does not fit. Or nobody was asked: the files of the new
    /// parent can't be made again, are too large for the AI, or are no text. It counts as a try.
    #[error("the change cannot be used: {why}")]
    NotUsable { why: String },
    /// `ModelError` says which of them count as a try.
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Fleet(#[from] FleetError),
}

/// Visits the app of a test world as one of its people, the way the router does it for a real person.
///
/// **Before a visit,** whoever made the world lets this person use the machine's version there
/// (`LiveStore::change_access`) and opens the gate. A copy still has the versions that people really use,
/// and a test school has everybody on the main app.
///
/// **One after another:** the caller runs the visits of one machine one at a time. The pass and the
/// machine say which visit an operation belongs to, so a hostile version that has two pages open at once
/// can use the pass of the other one.
pub trait Observations: Send + Sync {
    /// Sends one request to the app of a test world as this person, with a pass that works for this
    /// machine and only until the answer is here.
    ///
    /// - **Forms:** the rules of the router, and its code. Every GET gets a new form ID. A POST has to
    ///   bring one in `_form_id` that this person got from this machine in the last 24 hours. A request
    ///   that the router would not send on is not sent here either: the page then has the status of the
    ///   page that a real person would see (403, 409 or 413), and nothing else in it.
    /// - **Headers:** the app gets those that the router lets through, and none that the caller adds. The
    ///   page has only those that a browser would get. The address of a redirect is written as the router
    ///   writes it. The redirect is never followed: the caller decides about the next request.
    /// - **Status:** the app's own one, also an error of the app.
    /// - **Time and size** have the router's limits.
    ///
    /// Whatever is not the fault of the version is an error, and never a page or a refused operation.
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError>;

    /// A small record of this person in a test world. `Ok(None)` means that there is none. A store that
    /// fails is an error.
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
    /// What our data service wrote down, in the order in which it arrived there. It is everything that
    /// came from this machine with the pass of this visit until the page was here: also what was refused,
    /// and what the app did not wait for. A request without this pass, or one that is no operation of the
    /// contract, gets no data and is not in here.
    pub operations: Vec<DataOperation>,
    /// The form ID that the app was given with this request, so the only one that it can know for this
    /// page. If a form came in, it is that form's. `None`: the app was asked nothing.
    pub form_id: Option<FormId>,
}

/// One data operation of a version, also when it was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataOperation {
    pub contract: ContractName,
    pub operation: OperationName,
    pub kind: OperationKind,
    /// Whose data it was about, as far as the request says it: the pupil that it names, or else the person
    /// who asks. Nobody for assignments, which belong to a class.
    pub about: Vec<PersonId>,
    /// The classes that the request names. Nothing is looked up: a list of assignments without a filter
    /// names none, and neither does a hand-in.
    pub classes: Vec<ClassId>,
    /// Each field of the request, with `Hash::of` its value as JSON, with sorted names and no spaces. So a
    /// field that only has a new name can be told from one with another value. A filter that was not set
    /// is left out. The fields of a small record are `family`, `key` and, when it is saved, `value`. The
    /// step and the form ID are not in it, because they say nothing about the content.
    pub content: BTreeMap<FieldName, Hash>,
    /// `false`: it got no data and saved nothing.
    pub allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VisitError {
    /// It is of the live world, no app, gone, or not in the ledger. Nothing was sent.
    #[error("the machine is not the app of a test world")]
    NotATest,
    /// `NotReached`: nothing was sent. `NoAnswer`: something was, and may have saved. It is also the
    /// answer when the time was over, and when we don't know whether a save was done. `TooLarge`: the
    /// page, or more than a thousand operations.
    #[error(transparent)]
    Dial(#[from] DialError),
    /// The app answered, and the router would show it to nobody: a redirect to another site, say, or
    /// headers that don't fit. That is the fault of the version. `why` has no text of the app.
    #[error("nobody would see this answer: {why}")]
    NotShown { why: String },
    /// The database or the ledger failed, before the visit or during it, or saving is paused in the test
    /// world. Also when this person does not use the machine's version there: then nothing was sent.
    #[error(transparent)]
    Store(#[from] StoreError),
}
