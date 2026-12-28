//! Runs checks in a test world.

use super::Updates;
use crate::crawl::can_be_our_silence;
use std::future::poll_fn;
use std::task::Poll;
use yours_core::Answer;
use yours_core::formats::check::{Action, Check, Failure, FailureReason, Step};
use yours_core::ids::FamilyId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::system::Clock;
use yours_core::ports::versions::{CheckError, CheckRun, CheckWorth, StepRun, VisitError};
use yours_core::version::Verdict;

/// A whole check, in seconds, as when a wish is built. A version can answer each page just in time, for 200 steps.
const LONGEST_CHECK: u64 = 120;

/// What the owner and the next try hear about a check that took longer. Each time the same words, so that two rounds can
/// end in the same way.
pub(crate) const TOO_SLOW: &str = "did not end within 120 seconds. The pages are too slow.";

pub(crate) struct Question {
    pub check: Check,
    /// Whose check it is. `None`: the owner's.
    pub wish: Option<FamilyId>,
}

/// Questions that share a world, each with its number in its own list. The first is 1.
pub(super) type Numbered<'a> = Vec<(usize, &'a Question)>;

pub(super) fn numbered(questions: &[Question]) -> Numbered<'_> {
    (1..).zip(questions).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Says {
    Passed,
    Failed(Failed),
    /// Every step that failed had no answer. It can be the app, and once it proves nothing.
    Silent(NoAnswer),
    /// It was cut off after `LONGEST_CHECK`. Once can be a slow moment, so that proves nothing either.
    TooSlow,
    /// The check itself can't be used here, and asking again would not change it.
    NoCheck {
        why: String,
    },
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

fn place_of(check: usize, failure: &Failure) -> String {
    let (scene, step) = (u64::from(failure.scene), u64::from(failure.step));
    format!("check {check}, scene {scene}, step {step}")
}

/// The steps of its scene, up to the one that failed. `checks` is the whole list that the number is from.
fn steps_until<'a>(checks: &'a [Question], number: usize, failure: &Failure) -> Option<&'a [Step]> {
    let of = |number: u64| usize::try_from(number).ok();
    let check = &checks.get(number.checked_sub(1)?)?.check;
    let scene = of(failure.scene.into())?.checked_sub(1)?;
    let scene = check.scenes.as_slice().get(scene)?;
    scene.steps.as_slice().get(..of(failure.step.into())?)
}

impl NoAnswer {
    /// The same in two rounds if it is the same step.
    pub fn place(&self) -> String {
        place_of(self.check, &self.failure)
    }

    /// For the owner. `None`: it was not too large. `checks` are all that were asked, from the first one on.
    pub fn too_large(&self, checks: &[Question]) -> Option<String> {
        if self.failure.reason != FailureReason::PageTooLarge {
            return None;
        }
        // The check is the owner's, so its address can be told. After a link or a form, nobody knows it.
        let steps = steps_until(checks, self.check, &self.failure);
        let page = match steps.and_then(<[Step]>::last) {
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
    AtStep {
        /// As in `NoAnswer`.
        check: usize,
        failure: Failure,
    },
    /// The check has to type into a field that is something else in this app.
    NotTyped { why: String },
}

impl Failed {
    /// For the owner, about one of their own checks: what was wrong and where, and the page that it opened last. After a
    /// link or a form, nobody knows the page. What it showed is not in it. `checks` is the whole list of the release.
    pub fn told(&self, checks: &[Question]) -> String {
        let (check, failure) = match self {
            Self::AtStep { check, failure } => (*check, failure),
            Self::NotTyped { why } => return why.clone(),
        };
        let steps = steps_until(checks, check, failure).unwrap_or_default();
        let last = steps.iter().rev().find_map(|step| match step {
            Step::Do(action) => Some(action),
            Step::Expect(_) => None,
        });
        let page = match last {
            Some(Action::Open(path)) => format!(", on {path}"),
            Some(Action::Follow(_) | Action::Submit(_)) | None => String::new(),
        };
        format!("{:?} at {}{page}", failure.reason, place_of(check, failure))
    }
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
    /// The same, and it is the check that can't be used. In the plain new app, that is the owner's to repair.
    TheCheck {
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
        CheckError::BadCheck { .. } => Blame::TheCheck { why },
        // `NotATest`: the machine is gone, and it can switch itself off.
        // The others: nobody says which of the apps it was.
        CheckError::Visit(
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
            StepRun::Failed(failure) => {
                let check = number;
                return Says::Failed(Failed::AtStep { check, failure });
            }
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
pub(super) fn is_silent(failure: &Failure) -> bool {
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
            (no_answer @ (Self::Silent(_) | Self::TooSlow), _) => no_answer,
            (all, Self::Passed) => all,
            (_, one) => one,
        }
    }
}

/// `None`: the check took too long. Our clock is asked whenever it goes on, so it is at most one page late.
pub(crate) async fn in_time(
    clock: &dyn Clock,
    mut run: Answer<'_, CheckRun, CheckError>,
) -> Option<Result<CheckRun, CheckError>> {
    let began = clock.now();
    let ends = poll_fn(|context| {
        if clock.now().since(began) > LONGEST_CHECK {
            return Poll::Ready(None);
        }
        run.as_mut().poll(context).map(Some)
    });
    ends.await
}

impl Updates {
    /// All of them, one after the other, until one fails. If one is cut off, the next one doesn't begin: they share the
    /// world, and nobody knows what the first one still does there. `Err`: our own failure.
    pub(super) async fn ask(
        &self,
        world: &TestWorld,
        questions: &[(usize, &Question)],
    ) -> Result<Says, String> {
        let mut all = Says::Passed;
        for (number, Question { check, wish }) in questions {
            let run = self.parts.checks.run(check, wish.as_ref(), world);
            let one = match in_time(&*self.parts.clock, run).await {
                None => Says::TooSlow,
                Some(Ok(run)) => says(run, check, *number),
                Some(Err(error)) => match blame(error) {
                    Blame::TheCode { why } => Says::Failed(Failed::NotTyped { why }),
                    Blame::Nobody { why } => Says::Unsure { why },
                    Blame::TheCheck { why } => Says::NoCheck { why },
                    Blame::Us { why } => return Err(why),
                },
            };
            let is_last = matches!(one, Says::Failed(_) | Says::TooSlow);
            all = all.and(one);
            if is_last {
                break;
            }
        }
        Ok(all)
    }
}
