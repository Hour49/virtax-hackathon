//! Runs checks in a test world.

use super::Updates;
use crate::crawl::can_be_our_silence;
use yours_core::formats::check::{Action, Check, Failure, FailureReason, Step};
use yours_core::ids::FamilyId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::versions::{CheckError, CheckRun, CheckWorth, StepRun, VisitError};
use yours_core::version::Verdict;

pub(crate) struct Question {
    pub check: Check,
    /// Whose check it is. `None`: the owner's.
    pub wish: Option<FamilyId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Says {
    Passed,
    Failed(Failed),
    /// Every step that failed had no answer. It can be the app, and once it proves nothing.
    Silent(NoAnswer),
    Unsure {
        why: String,
    },
}

/// The first step without an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NoAnswer {
    /// Of the check, if several are asked. The first is 1.
    pub check: usize,
    pub failure: Failure,
}

impl NoAnswer {
    /// The same in two rounds if it is the same step.
    pub fn place(&self) -> String {
        let (scene, step) = (self.failure.scene, self.failure.step);
        let (scene, step) = (u64::from(scene), u64::from(step));
        format!("check {}, scene {scene}, step {step}", self.check)
    }

    fn step<'a>(&self, checks: &'a [Question]) -> Option<&'a Step> {
        let at = |number: u64| usize::try_from(number).ok()?.checked_sub(1);
        let check = &checks.get(self.check.checked_sub(1)?)?.check;
        let scene = check.scenes.as_slice();
        let scene = scene.get(at(self.failure.scene.into())?)?;
        scene.steps.as_slice().get(at(self.failure.step.into())?)
    }

    /// For the owner. `None`: it was not too large. `checks` are all that were asked, from the first one on.
    pub fn too_large(&self, checks: &[Question]) -> Option<String> {
        if self.failure.reason != FailureReason::PageTooLarge {
            return None;
        }
        // The check is the owner's, so its address can be told. After a link or a form, nobody knows it.
        let page = match self.step(checks) {
            Some(Step::Do(Action::Open(path))) => format!("the page {path}"),
            _ => "a page".to_owned(),
        };
        Some(format!(
            "{page} is too large for our tests ({})",
            self.place()
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failed {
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
        // The others: nobody says which of the apps it was.
        CheckError::BadCheck { .. }
        | CheckError::Visit(
            VisitError::Dial(_) | VisitError::NotShown { .. } | VisitError::NotATest,
        ) => Blame::Nobody { why },
        CheckError::NotBegun(_) | CheckError::Visit(VisitError::Store(_)) => Blame::Us { why },
    }
}

pub(crate) fn says(run: CheckRun, check: &Check, number: usize) -> Says {
    if run.passed(check) {
        return Says::Passed;
    }
    let mut silent = None;
    for step in run.steps {
        match step {
            StepRun::Failed(failure) if is_silent(&failure) => {
                silent.get_or_insert(failure);
            }
            StepRun::Failed(failure) => return Says::Failed(Failed::AtStep(failure)),
            StepRun::Passed | StepRun::NotReached => {}
        }
    }
    match silent {
        Some(failure) => Says::Silent(NoAnswer {
            check: number,
            failure,
        }),
        None => {
            let why = "a check was cut off".to_owned();
            Says::Unsure { why }
        }
    }
}

/// The reason and the page stay in it, for the next try. We know as little about a page that is too large.
fn is_silent(failure: &Failure) -> bool {
    let status = failure.observed.status;
    matches!(
        failure.reason,
        FailureReason::RequestFailed | FailureReason::PageTooLarge
    ) || status.is_some_and(can_be_our_silence)
}

/// What its own check says in the app without the wish. By the rule of the first build, it has to fail there.
/// `LooksDifferent`: it proves nothing, so a person decides.
pub(super) fn without_the_wish(run: &CheckRun, check: &Check) -> Verdict {
    if run.steps.len() != check.count_steps() {
        return Verdict::Unsure;
    }
    // What failed after a step without an answer can be missing because of that step.
    let gave_none = |step: &StepRun| matches!(step, StepRun::Failed(failure) if is_silent(failure));
    let answers = run.steps.iter().take_while(|step| !gave_none(step));
    let before = CheckRun {
        steps: answers.cloned().collect(),
    };
    match before.without_the_wish(check) {
        CheckWorth::Useful => Verdict::Passed,
        CheckWorth::Ambiguous => Verdict::LooksDifferent,
        CheckWorth::ProvesNothing if before.steps.len() < run.steps.len() => Verdict::Unsure,
        CheckWorth::ProvesNothing => Verdict::LooksDifferent,
    }
}

impl Says {
    /// What several checks say together, in their order.
    pub fn and(self, next: Self) -> Self {
        match (self, next) {
            (failed @ Self::Failed(_), _) | (_, failed @ Self::Failed(_)) => failed,
            // The first place counts, so that two rounds can end in the same one.
            (silent @ Self::Silent(_), _) => silent,
            (all, Self::Passed) => all,
            (_, one) => one,
        }
    }
}

impl Updates {
    /// All of them, one after the other, until one fails. The first one has this number. `Err`: our own
    /// failure.
    pub(super) async fn ask(
        &self,
        world: &TestWorld,
        first: usize,
        questions: &[Question],
    ) -> Result<Says, String> {
        let mut all = Says::Passed;
        for (number, Question { check, wish }) in (first..).zip(questions) {
            let one = match self.parts.checks.run(check, wish.as_ref(), world).await {
                Ok(run) => says(run, check, number),
                Err(error) => match blame(error) {
                    Blame::TheCode { why } => Says::Failed(Failed::NotTyped { why }),
                    Blame::Nobody { why } => Says::Unsure { why },
                    Blame::Us { why } => return Err(why),
                },
            };
            all = all.and(one);
            if matches!(all, Says::Failed(_)) {
                break;
            }
        }
        Ok(all)
    }
}
