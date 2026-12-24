//! The steps of taking a copy, and of making the point of a test school.

use super::Parts;
use serde_json::Value;
use yours_core::Answer;
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId};
use yours_core::operation::{Found, Made, SoFar, Step, StepError};
use yours_core::ports::live::StoreError;
use yours_core::ports::platform::{Tag, Which};
use yours_core::serves::World;

pub(super) const TAKE_THE_POINT: &str = "take the point";
const MAKE_THE_SCHOOL: &str = "make the school";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Does {
    /// Does nothing by itself. On the way back it comes last and removes the point, so nobody waits
    /// for that.
    Begin,
    PauseSaves,
    TakeThePoint {
        of: Database,
    },
    /// Until then, the point can still get what is saved now.
    PointIsReady,
    LetSavesIn,
    MakeTheSchool(ReleaseId),
    /// The point has all of it.
    RemoveTheSchool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Database {
    Live,
    School,
}

struct Work {
    does: Does,
    name: &'static str,
    parts: Parts,
}

fn plan(parts: &Parts, all: impl IntoIterator<Item = (Does, &'static str)>) -> Vec<Box<dyn Step>> {
    let steps = all.into_iter().map(|(does, name)| {
        let parts = parts.clone();
        Box::new(Work { does, name, parts }) as Box<dyn Step>
    });
    steps.collect()
}

pub(super) fn copy(parts: &Parts) -> Vec<Box<dyn Step>> {
    let of = Database::Live;
    plan(
        parts,
        [
            (Does::Begin, "begin"),
            (Does::PauseSaves, "pause saves"),
            (Does::TakeThePoint { of }, TAKE_THE_POINT),
            (Does::PointIsReady, "wait for the point"),
            (Does::LetSavesIn, "let saves in"),
        ],
    )
}

pub(super) fn school(parts: &Parts, release: &ReleaseId) -> Vec<Box<dyn Step>> {
    let of = Database::School;
    plan(
        parts,
        [
            (Does::Begin, "begin"),
            (Does::MakeTheSchool(release.clone()), MAKE_THE_SCHOOL),
            (Does::TakeThePoint { of }, TAKE_THE_POINT),
            (Does::PointIsReady, "wait for the point"),
            (Does::RemoveTheSchool, "remove the school's machine"),
        ],
    )
}

impl Step for Work {
    fn name(&self) -> &str {
        self.name
    }

    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(self.act(so_far))
    }

    fn look<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async move {
            if self.is_point_of_no_return() {
                // Doing it again does no harm, and afterwards it is certain.
                return self.act(so_far).await.map(Found::Done);
            }
            Ok(Found::Unsure)
        })
    }

    fn undo<'a>(&'a self, so_far: &'a SoFar, _: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async move {
            match &self.does {
                Does::Begin => self.remove_points(&so_far.tag.operation).await,
                Does::PauseSaves => self.let_saves_in().await,
                Does::MakeTheSchool(_) => self.parts.schools.remove(&so_far.tag).await,
                Does::TakeThePoint { .. }
                | Does::PointIsReady
                | Does::LetSavesIn
                | Does::RemoveTheSchool => Ok(()),
            }
        })
    }

    /// From then on, the point is complete and stays.
    fn is_point_of_no_return(&self) -> bool {
        matches!(self.does, Does::LetSavesIn | Does::RemoveTheSchool)
    }
}

impl Work {
    async fn act(&self, so_far: &SoFar) -> Result<Made, StepError> {
        let parts = &self.parts;
        match &self.does {
            Does::Begin => {}
            Does::PauseSaves => {
                // Whoever saves from now on waits, and is not refused.
                parts.pages.hold_saves().await;
                let paused = parts.release.close_gate(&World::Live).await;
                paused.map_err(store)?;
            }
            Does::TakeThePoint { of } => {
                let machine = match of {
                    Database::Live => parts.database.machine().await?,
                    Database::School => {
                        MachineId::new(made(so_far, MAKE_THE_SCHOOL)?).map_err(failed)?
                    }
                };
                let point = parts.points.capture(&machine, &so_far.tag).await?;
                return Ok(Value::String(point.as_str().to_owned()));
            }
            Does::PointIsReady => {
                let point = PointId::new(made(so_far, TAKE_THE_POINT)?).map_err(failed)?;
                parts.points.ready(&point).await?;
            }
            Does::LetSavesIn => self.let_saves_in().await?,
            Does::MakeTheSchool(release) => {
                let machine = parts.schools.make(release, &so_far.tag).await?;
                return Ok(Value::String(machine.as_str().to_owned()));
            }
            Does::RemoveTheSchool => {
                let made_by = Tag {
                    step: SCHOOL_STEP,
                    ..so_far.tag.clone()
                };
                parts.schools.remove(&made_by).await?;
            }
        }
        Ok(Value::Null)
    }

    async fn let_saves_in(&self) -> Result<(), StepError> {
        let opened = self.parts.release.open_gate(&World::Live).await;
        opened.map_err(store)?;
        // Before that, the database would refuse them. If it does not open, the router gives them back.
        self.parts.pages.let_saves_go();
        Ok(())
    }

    /// Also one whose answer got lost. One that shows up later has the tag of an operation that was
    /// undone, and the regular cleanup removes it.
    async fn remove_points(&self, operation: &OperationId) -> Result<(), StepError> {
        let points = &self.parts.points;
        for point in points.list(&Which::AllOurs).await? {
            if point.tag.is_some_and(|tag| tag.operation == *operation) {
                points.remove(&point.id).await?;
            }
        }
        Ok(())
    }
}

/// Where `MakeTheSchool` is in its plan: its tag has this number.
const SCHOOL_STEP: usize = 1;

fn made<'a>(so_far: &'a SoFar, step: &str) -> Result<&'a str, StepError> {
    let made = so_far.made(step).and_then(Value::as_str);
    made.ok_or_else(|| failed(format!("the ledger does not know what {step:?} made")))
}

pub(super) fn failed(why: impl ToString) -> StepError {
    let why = why.to_string();
    StepError::Failed { why }
}

pub(super) fn store(error: StoreError) -> StepError {
    match error {
        StoreError::Unknown { why } => StepError::Unknown { why },
        StoreError::Failed { .. } | StoreError::Refused { .. } | StoreError::Damaged { .. } => {
            failed(error)
        }
    }
}
