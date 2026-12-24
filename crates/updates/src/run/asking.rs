//! Runs checks in a test world.

use super::Updates;
use yours_core::formats::check::{Check, Failure};
use yours_core::ids::FamilyId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::versions::{CheckError, StepRun, VisitError};

pub(super) struct Question {
    pub check: Check,
    /// Whose check it is. `None`: the owner's.
    pub wish: Option<FamilyId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Says {
    Passed,
    Failed(Failure),
    Unsure { why: String },
}

/// What an error of a test says. `Ok`: the app in the world can have caused it, so nobody knows how the
/// test would have ended. `Err`: it was us.
pub(super) fn who_failed(error: CheckError) -> Result<String, String> {
    let why = error.to_string();
    match error {
        // `NotATest`: the machine is gone, and it can switch itself off.
        CheckError::BadCheck { .. }
        | CheckError::Visit(VisitError::Dial(_) | VisitError::NotATest) => Ok(why),
        CheckError::Visit(VisitError::Store(_)) => Err(why),
    }
}

impl Updates {
    /// All of them, one after the other, until one fails. `Err`: our own failure.
    pub(super) async fn ask(
        &self,
        world: &TestWorld,
        questions: &[Question],
    ) -> Result<Says, String> {
        let mut says = Says::Passed;
        for Question { check, wish } in questions {
            match self.parts.checks.run(check, wish.as_ref(), world).await {
                Ok(run) if run.passed() => {}
                Ok(run) => {
                    let failed = run.steps.into_iter().find_map(|step| match step {
                        StepRun::Failed(failure) => Some(failure),
                        StepRun::Passed | StepRun::NotReached => None,
                    });
                    match failed {
                        Some(failure) => return Ok(Says::Failed(failure)),
                        None => {
                            let why = "a check ran no step".to_owned();
                            says = Says::Unsure { why };
                        }
                    }
                }
                Err(error) => {
                    let why = who_failed(error)?;
                    says = Says::Unsure { why };
                }
            }
        }
        Ok(says)
    }
}
