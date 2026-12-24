//! Runs checks in a test world.

use super::Updates;
use yours_core::formats::check::{Check, Failure};
use yours_core::ids::FamilyId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::versions::{CheckError, CheckRun, StepRun, VisitError};

pub(super) struct Question {
    pub check: Check,
    /// Whose check it is. `None`: the owner's.
    pub wish: Option<FamilyId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Says {
    Passed,
    Failed(Failed),
    Unsure { why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Failed {
    AtStep(Failure),
    /// The check has to type into a field that is something else in this app.
    NotTyped {
        why: String,
    },
}

/// Who is to blame for a test that did not come to its end.
pub(super) enum Blame {
    /// Another try could do better.
    TheCode {
        why: String,
    },
    /// The app in the world can have caused it, so nobody knows how the test would have ended.
    Nobody {
        why: String,
    },
    Us {
        why: String,
    },
}

pub(super) fn blame(error: CheckError) -> Blame {
    let why = error.to_string();
    match error {
        CheckError::NotTyped { .. } => Blame::TheCode { why },
        // `NotATest`: the machine is gone, and it can switch itself off.
        CheckError::BadCheck { .. }
        | CheckError::Visit(VisitError::Dial(_) | VisitError::NotATest) => Blame::Nobody { why },
        CheckError::Visit(VisitError::Store(_)) => Blame::Us { why },
    }
}

/// What one run of a check shows. A run without steps proves nothing.
fn says(run: CheckRun) -> Says {
    if run.passed() {
        return Says::Passed;
    }
    let failed = run.steps.into_iter().find_map(|step| match step {
        StepRun::Failed(failure) => Some(failure),
        StepRun::Passed | StepRun::NotReached => None,
    });
    match failed {
        Some(failure) => Says::Failed(Failed::AtStep(failure)),
        None => {
            let why = "a check ran no step".to_owned();
            Says::Unsure { why }
        }
    }
}

impl Updates {
    /// All of them, one after the other, until one fails. `Err`: our own failure.
    pub(super) async fn ask(
        &self,
        world: &TestWorld,
        questions: &[Question],
    ) -> Result<Says, String> {
        let mut all = Says::Passed;
        for Question { check, wish } in questions {
            match self.parts.checks.run(check, wish.as_ref(), world).await {
                Ok(run) => match says(run) {
                    Says::Passed => {}
                    failed @ Says::Failed(_) => return Ok(failed),
                    unsure @ Says::Unsure { .. } => all = unsure,
                },
                Err(error) => match blame(error) {
                    Blame::TheCode { why } => return Ok(Says::Failed(Failed::NotTyped { why })),
                    Blame::Nobody { why } => all = Says::Unsure { why },
                    Blame::Us { why } => return Err(why),
                },
            }
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_that_ran_no_step_has_not_passed() {
        for steps in [vec![], vec![StepRun::Passed, StepRun::NotReached]] {
            let says = says(CheckRun { steps });
            assert!(matches!(says, Says::Unsure { .. }), "{says:?}");
        }
        let steps = vec![StepRun::Passed];
        assert_eq!(says(CheckRun { steps }), Says::Passed);
    }
}
