//! Fakes that give the answers of a test: `Checks`, `Rebuild` and `Observations`, once from a list and
//! once from a function. For what they do not know, they fail and say so.

use crate::fault::Faults;
use crate::lock;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use yours_core::Answer;
use yours_core::formats::check::{
    Action, Check, Expectation, Failure, FailureReason, Observed, Step, StepKind,
};
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::formats::release::{ContractName, FieldName, OperationKind, OperationName};
use yours_core::formats::{FormatOne, Route};
use yours_core::ids::{FamilyId, Hash, MachineId, PersonId, TestWorldId, VersionId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{Page, PageRequest};
use yours_core::ports::live::StoreError;
use yours_core::ports::model::ModelError;
use yours_core::ports::versions::{
    CheckError, CheckRun, Checks, DataOperation, Observation, Observations, Rebuild, RebuildError,
    RebuildOrder, Rebuilt, StepRun, VisitError,
};
use yours_core::text::Invalid;

fn kind(step: &Step) -> StepKind {
    match step {
        Step::Do(Action::Open(_)) => StepKind::Open,
        Step::Do(Action::Follow(_)) => StepKind::Follow,
        Step::Do(Action::Submit(_)) => StepKind::Submit,
        Step::Expect(Expectation::ExpectStatus(_)) => StepKind::ExpectStatus,
        Step::Expect(Expectation::ExpectText { .. }) => StepKind::ExpectText,
        Step::Expect(Expectation::ExpectCount(_)) => StepKind::ExpectCount,
        Step::Expect(Expectation::ExpectOrder { .. }) => StepKind::ExpectOrder,
        Step::Expect(Expectation::ExpectAbsent { .. }) => StepKind::ExpectAbsent,
        Step::Expect(Expectation::ExpectField(_)) => StepKind::ExpectField,
        Step::Expect(Expectation::ExpectRecord { .. }) => StepKind::ExpectRecord,
    }
}

/// The run of a check in which these steps fail, and all others pass. The places count from 1:
/// scene, then step. After a failed action, the rest of its scene is not reached, whatever `fails`
/// says about it.
pub fn check_run(check: &Check, fails: &[(u64, u64, FailureReason)]) -> Result<CheckRun, Invalid> {
    let mut steps = Vec::new();
    for (scene_number, scene) in (1..).zip(check.scenes.as_slice()) {
        let mut stopped = false;
        for (number, step) in (1..).zip(scene.steps.as_slice()) {
            let mut planned = fails.iter();
            let reason = planned.find(|(s, n, _)| (*s, *n) == (scene_number, number));
            steps.push(match reason {
                _ if stopped => StepRun::NotReached,
                None => StepRun::Passed,
                Some((_, _, reason)) => {
                    stopped = matches!(step, Step::Do(_));
                    StepRun::Failed(Failure {
                        version: FormatOne,
                        scene: scene_number.try_into()?,
                        step: number.try_into()?,
                        operation: kind(step),
                        reason: *reason,
                        observed: Observed {
                            path: Route::new("/")?,
                            status: Some(200.try_into()?),
                            text: "What the page showed.".to_owned(),
                            truncated: false,
                        },
                    })
                }
            });
        }
    }
    Ok(CheckRun { steps })
}

type Judge = Box<
    dyn Fn(&Check, Option<&FamilyId>, &TestWorld) -> Result<CheckRun, CheckError> + Send + Sync,
>;

/// The fake of `Checks`. The test decides how each run ends, best with `check_run`.
pub struct FakeChecks {
    judge: Judge,
    runs: Mutex<Vec<(Option<FamilyId>, TestWorldId)>>,
    /// The next run fails like this.
    pub faults: Faults<(), CheckError>,
    /// The next run ends after so many steps, and says nothing about the others.
    pub cut_off: Faults<(), usize>,
}

impl FakeChecks {
    pub fn new(
        judge: impl Fn(&Check, Option<&FamilyId>, &TestWorld) -> Result<CheckRun, CheckError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            judge: Box::new(judge),
            runs: Mutex::default(),
            faults: Faults::default(),
            cut_off: Faults::default(),
        }
    }

    /// Whose check ran in which world, in order.
    pub fn runs(&self) -> Vec<(Option<FamilyId>, TestWorldId)> {
        lock(&self.runs).clone()
    }
}

impl Checks for FakeChecks {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            lock(&self.runs).push((wish.cloned(), world.id.clone()));
            match self.faults.take(&()) {
                Some(error) => Err(error),
                None => {
                    let mut run = (self.judge)(check, wish, world)?;
                    if let Some(steps) = self.cut_off.take(&()) {
                        run.steps.truncate(steps);
                    }
                    Ok(run)
                }
            }
        })
    }
}

/// The fake of `Rebuild`: one answer for each version and try.
#[derive(Default)]
pub struct FakeRebuild {
    answers: Mutex<BTreeMap<(VersionId, u8), Result<Rebuilt, RebuildError>>>,
    orders: Mutex<Vec<RebuildOrder>>,
}

impl FakeRebuild {
    pub fn answer(
        &self,
        version: &VersionId,
        try_number: u8,
        answer: Result<Rebuilt, RebuildError>,
    ) {
        lock(&self.answers).insert((version.clone(), try_number), answer);
    }

    /// Every order so far. A test can look that the last failure and the number of the try are right.
    pub fn orders(&self) -> Vec<RebuildOrder> {
        lock(&self.orders).clone()
    }
}

impl Rebuild for FakeRebuild {
    fn rebuild<'a>(&'a self, order: &'a RebuildOrder) -> Answer<'a, Rebuilt, RebuildError> {
        Box::pin(async move {
            lock(&self.orders).push(order.clone());
            let id = (order.version.clone(), order.try_number);
            let answer = lock(&self.answers).get(&id).cloned();
            answer.unwrap_or_else(|| {
                let why = format!("no answer planned for {}, try {}", id.0, id.1);
                Err(ModelError::Refused { why }.into())
            })
        })
    }
}

/// The fake of `Observations`: what a visit shows, and what is saved, as a test lists it.
#[derive(Default)]
pub struct FakeObservations {
    /// By machine, person and path.
    visits: Mutex<BTreeMap<(MachineId, PersonId, String), Observation>>,
    records: Mutex<BTreeMap<(TestWorldId, PersonId, String), Value>>,
    /// The next visit fails like this.
    pub faults: Faults<(), VisitError>,
}

fn name(record: &ExtraRef) -> String {
    format!("{}/{}", record.family, record.key)
}

impl FakeObservations {
    /// The machine is then one of a test world.
    pub fn shows(&self, machine: &MachineId, person: &PersonId, path: &str, what: Observation) {
        let id = (machine.clone(), person.clone(), path.to_owned());
        lock(&self.visits).insert(id, what);
    }

    pub fn has_record(
        &self,
        world: &TestWorldId,
        person: &PersonId,
        record: &ExtraRef,
        value: Value,
    ) {
        let id = (world.clone(), person.clone(), name(record));
        lock(&self.records).insert(id, value);
    }
}

impl Observations for FakeObservations {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async move {
            if let Some(error) = self.faults.take(&()) {
                return Err(error);
            }
            let visits = lock(&self.visits);
            if !visits.keys().any(|(known, _, _)| known == machine) {
                return Err(VisitError::NotATest);
            }
            let id = (machine.clone(), person.clone(), request.path.clone());
            visits.get(&id).cloned().ok_or_else(|| {
                let why = format!("no visit planned for {person} at {}", request.path);
                StoreError::Failed { why }.into()
            })
        })
    }

    fn record<'a>(
        &'a self,
        world: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        Box::pin(async move {
            let id = (world.clone(), person.clone(), name(record));
            Ok(lock(&self.records).get(&id).cloned())
        })
    }
}

/// Who asked what in a visit.
#[derive(Clone)]
pub struct Asked {
    pub machine: MachineId,
    pub person: PersonId,
    pub request: PageRequest,
}

type Answers = Box<dyn Fn(&Asked) -> Result<Observation, VisitError> + Send + Sync>;

/// `Observations` whose pages come from a function, so they can follow from what was saved before. It
/// keeps every request, and has no records.
pub struct FakeApp {
    answers: Answers,
    asked: Mutex<Vec<Asked>>,
}

impl FakeApp {
    pub fn new(
        answers: impl Fn(&Asked) -> Result<Observation, VisitError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            answers: Box::new(answers),
            asked: Mutex::default(),
        }
    }

    /// Every request so far, in order.
    pub fn asked(&self) -> Vec<Asked> {
        lock(&self.asked).clone()
    }
}

impl Observations for FakeApp {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async move {
            let asked = Asked {
                machine: machine.clone(),
                person: person.clone(),
                request: request.clone(),
            };
            lock(&self.asked).push(asked.clone());
            (self.answers)(&asked)
        })
    }

    fn record<'a>(
        &'a self,
        _: &'a TestWorldId,
        _: &'a PersonId,
        _: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        let why = "this fake has no records".to_owned();
        Box::pin(async { Err(StoreError::Failed { why }) })
    }
}

/// A page with this status and HTML, made without a data operation.
pub fn html(status: u16, body: &str) -> Observation {
    Observation {
        page: Page {
            status,
            headers: vec![],
            body: body.as_bytes().to_vec(),
        },
        operations: vec![],
    }
}

/// The version asked for this small record of the person, and got an answer.
#[allow(clippy::unwrap_used)] // As the other builders of test data.
pub fn asks_for(family: &str, key: &str) -> DataOperation {
    let field = |(name, value): (&str, &str)| {
        let json = Value::from(value).to_string();
        (FieldName::new(name).unwrap(), Hash::of(json.as_bytes()))
    };
    DataOperation {
        contract: ContractName::new("class-app-v1").unwrap(),
        operation: OperationName::new("extras.get").unwrap(),
        kind: OperationKind::Read,
        about: vec![],
        classes: vec![],
        content: [("family", family), ("key", key)].map(field).into(),
        allowed: true,
    }
}
