//! How far a wish is, from its row and its operation.

use super::steps::{Asked, Done, LAST_TRY, Plan, ended};
use super::{Doing, Look, NotYet, later};
use serde::Deserialize;
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::version::WishState;

impl Look {
    /// `row` is the state in the row of the wish, if it has one yet.
    pub(super) fn at(operation: &Operation, row: Option<WishState>) -> Result<Self, NotYet> {
        match operation.state {
            // `blocks` writes `NotBuilt`, and the step after it has nothing to do then. Only the operation doesn't say yet
            // that it is done.
            OperationState::Open if row != Some(WishState::NotBuilt) => working(operation, row),
            OperationState::Open | OperationState::Done => {
                let step = |name: &str| operation.steps.iter().find(|step| step.name == name);
                let plan = Plan::of(&operation.steps);
                let end = ended(&operation.id, plan, |name| match &step(name)?.state {
                    StepState::Done(made) => Some(made),
                    StepState::Waiting | StepState::Started | StepState::Undone => None,
                });
                end.map(Self::Ended)
            }
            // Somebody took it back by hand.
            OperationState::Undoing | OperationState::Undone => Err(NotYet::NoSuchWish),
        }
    }
}

/// It counts the answers that were no good, and not the steps: a step that has nothing to do is a step too, and
/// "try 3 of 3" would frighten somebody whose wish is as good as built.
fn working(operation: &Operation, row: Option<WishState>) -> Result<Look, NotYet> {
    let unread = |error| later(&operation.id, error);
    let asked = Asked::deserialize(&operation.input).map_err(unread)?;
    // Nobody asks about a wish from before that question.
    let mut is_okay = !Plan::of(&operation.steps).asks_if_okay();
    let (mut okay, mut test, mut code, mut is_frozen) = (1, 1, 1, false);
    for step in &operation.steps {
        let StepState::Done(made) = &step.state else {
            break;
        };
        match Done::deserialize(made).map_err(unread)? {
            Done::Unusable(_) if is_frozen => code += 1,
            Done::Unusable(_) if is_okay => test += 1,
            Done::Unusable(_) => okay += 1,
            Done::Okay => is_okay = true,
            Done::Frozen(_) => is_frozen = true,
            Done::Skipped
            | Done::App(_)
            | Done::Built(_)
            | Done::Missed(_)
            | Done::Cards(_)
            | Done::No(_) => {}
        }
    }
    let has_begun = operation
        .steps
        .iter()
        .any(|step| step.state != StepState::Waiting);
    let (doing, try_number) = if !has_begun {
        (Doing::Nothing, 1)
    } else if !is_okay {
        (Doing::AsksIfOkay, okay)
    } else if !is_frozen {
        (Doing::WritesTest, test)
    } else if row == Some(WishState::Checking) {
        // It stays so until the trial begins. For a moment after a failed try, it still speaks of that one.
        (Doing::RunsTest, code)
    } else {
        (Doing::WritesCode, code)
    };
    Ok(Look::Working {
        since: asked.wish.at,
        doing,
        // After the last one, only the end has to be written down.
        try_number: LAST_TRY.min(try_number),
    })
}
