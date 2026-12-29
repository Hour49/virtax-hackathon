//! What the owner's checks of the live release say about a wish (spec 04). It is a warning and never a no.

use super::app::{App, sources};
use super::run::Fresh;
use super::steps::{Job, Stop, later};
use crate::change::apply;
use serde::{Deserialize, Serialize};
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::formats::change::Change;
use yours_core::formats::check::{
    Action, Check, Expectation, Failure, FailureReason, FormTarget, LinkTarget, Step, Submit,
};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::versions::StepRun;
use yours_core::text::Text;
use yours_core::time::Time;

/// Would this version come along, if the next update were today? Don't log it: a check can quote what stands on a page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnerChecks {
    /// We don't know. Also for a wish from before these checks ran.
    #[default]
    NotTried,
    /// All of them. That is no promise: the next release brings its own.
    Passed,
    /// The first one that fails with the wish, and doesn't without any.
    Fails {
        /// Of the test person in the scene that fails.
        role: Role,
        misses: Misses,
    },
}

/// What the first step that failed was looking for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Misses {
    /// `expect_text`, if its place doesn't have the text or is missing. If the place is there twice, it is `Else`.
    Text(Text<4096>),
    /// `expect_absent`, only if its place has the text. If the place is missing or there twice, or if the page broke, it is
    /// `Else`.
    NotAbsent(Text<4096>),
    /// `follow`, by its text.
    Link(Label),
    /// `submit`, by its label or its heading.
    Form(Label),
    /// Every other step.
    Else,
}

impl Misses {
    /// A person reads it, so it may say no more than the reason does. If the place of a text is missing or there twice,
    /// nobody has looked for the text. From 500 on, the check runner says nothing about it either.
    fn of(step: &Step, failure: &Failure) -> Self {
        let reason = failure.reason;
        let status = failure.observed.status.map(u64::from);
        let broke = status.is_some_and(|status| status >= 500);
        match step {
            Step::Expect(Expectation::ExpectText { contains, .. })
                if reason != FailureReason::AmbiguousTarget =>
            {
                Self::Text(contains.clone())
            }
            Step::Expect(Expectation::ExpectAbsent { text, .. })
                if reason == FailureReason::ExpectationFailed && !broke =>
            {
                Self::NotAbsent(text.clone())
            }
            Step::Do(Action::Follow(LinkTarget::Link { link, .. })) => Self::Link(link.clone()),
            Step::Do(Action::Submit(Submit {
                form: FormTarget::Label { label, .. } | FormTarget::Heading { heading: label },
                ..
            })) => Self::Form(label.clone()),
            Step::Do(
                Action::Open(_)
                | Action::Follow(LinkTarget::DataId { .. })
                | Action::Submit(Submit {
                    form: FormTarget::DataId { .. },
                    ..
                }),
            )
            | Step::Expect(
                Expectation::ExpectText { .. }
                | Expectation::ExpectAbsent { .. }
                | Expectation::ExpectStatus(_)
                | Expectation::ExpectCount(_)
                | Expectation::ExpectOrder { .. }
                | Expectation::ExpectField(_)
                | Expectation::ExpectRecord { .. },
            ) => Self::Else,
        }
    }
}

impl Job {
    /// In the app with the whole change. Nothing is tried twice, and whatever goes wrong costs the wish nothing. It waits
    /// only while a test world can still be there.
    pub(super) async fn owner_checks(
        &self,
        app: &App,
        change: &Change,
    ) -> Result<OwnerChecks, Stop> {
        match self.asked_of_the_owner(app, change).await {
            Err(stop @ Stop::Left { .. }) => Err(stop),
            Err(stop) => {
                let (wish, kind) = (&self.asked.wish.version, stop.kind());
                tracing::warn!(%wish, kind, "nobody knows what the owner's checks say about it");
                Ok(OwnerChecks::NotTried)
            }
            says => says,
        }
    }

    /// Every error but `Left` means that nobody knows.
    async fn asked_of_the_owner(&self, app: &App, change: &Change) -> Result<OwnerChecks, Stop> {
        let release = self.tools.ports.releases.release(&app.release).await;
        let checks = release.map_err(later)?.owner_checks;
        let changed = apply(&sources(&app.files), change.as_slice());
        let changed = changed.map_err(|_| later("a change that has passed doesn't fit its app"))?;

        let with_it = self.fresh(app, &changed).await?;
        let mut says = self.play(&with_it, &checks, true).await?;
        let tried = says.len();
        let Some(fails) = says.pop().flatten() else {
            return Ok(OwnerChecks::Passed);
        };
        // The wishes below can be why, so none of them is in it either.
        let normal = Fresh {
            copy: with_it.copy,
            files: vec![],
            changed: &[],
        };
        let checks = checks.get(..tried).unwrap_or_default();
        match self.play(&normal, checks, false).await?.pop() {
            Some(None) => Ok(fails),
            Some(Some(_)) | None => Err(later("check: one of the owner fails without any wish")),
        }
    }

    /// Plays them in their order in one fresh world. What each one that ran says: `None` if it passed.
    async fn play(
        &self,
        fresh: &Fresh<'_>,
        checks: &[Check],
        ends_with_the_first_failure: bool,
    ) -> Result<Vec<Option<OwnerChecks>>, Stop> {
        let says = match self.new_world(fresh, checks).await {
            Ok(world) => {
                let says = self.play_in(&world, checks, ends_with_the_first_failure);
                self.unless_taken(&world, says.await).await
            }
            Err(stop) => Err(stop),
        };
        self.remove_worlds().await?;
        says
    }

    async fn play_in(
        &self,
        world: &TestWorld,
        checks: &[Check],
        ends_with_the_first_failure: bool,
    ) -> Result<Vec<Option<OwnerChecks>>, Stop> {
        let mut says = vec![];
        // They share the time, or each could take that long.
        let started = self.tools.ports.clock.now();
        for check in checks {
            let failed = self.failed(check, world, started).await?;
            let is_last = failed.is_some() && ends_with_the_first_failure;
            says.push(failed);
            if is_last {
                break;
            }
        }
        Ok(says)
    }

    /// The first step that failed. A later one doesn't count: it can come from the first.
    async fn failed(
        &self,
        check: &Check,
        world: &TestWorld,
        started: Time,
    ) -> Result<Option<OwnerChecks>, Stop> {
        // The owner's checks are of no wish.
        let run = self.tools.ports.checks.run(check, None, world);
        let run = self.in_time(started, run).await;
        let run = run.ok_or_else(|| later("check: those of the owner took too long"))?;
        let run = run.map_err(later)?;
        if run.steps.len() != check.count_steps() {
            return Err(later("check: a run has not one result for each step"));
        }
        let scenes = check.scenes.as_slice().iter();
        let steps = scenes.flat_map(|scene| {
            let steps = scene.steps.as_slice().iter();
            steps.map(|step| (&scene.person, step))
        });
        let mut ended = steps.zip(&run.steps);
        let Some(((person, step), end)) = ended.find(|(_, end)| **end != StepRun::Passed) else {
            return Ok(None);
        };
        match end {
            StepRun::Failed(failure) if !can_be_our_silence(failure) => {
                let role = self.tools.app.known.role(person);
                let role = role.ok_or_else(|| later("check: a person who is not in the school"))?;
                let misses = Misses::of(step, failure);
                Ok(Some(OwnerChecks::Fails { role, misses }))
            }
            StepRun::Passed | StepRun::Failed(_) | StepRun::NotReached => {
                Err(later("check: one of the owner has no clear end"))
            }
        }
    }
}

/// No answer, one that nobody could read to its end, or one that says the app is not there.
fn can_be_our_silence(failure: &Failure) -> bool {
    let status = failure.observed.status.map(u64::from);
    matches!(
        failure.reason,
        FailureReason::RequestFailed | FailureReason::PageTooLarge
    ) || matches!(status, Some(502..=504))
}

#[cfg(test)]
mod tests {
    use super::super::blocks::Missed;
    use super::OwnerChecks;
    use serde_json::json;

    /// A wish that was ready before this version of the program can still be tried.
    #[test]
    fn an_older_row_says_that_nobody_tried_them() {
        let row = json!({ "not_noticed": [], "not_looked_at": [] });
        let missed: Missed = serde_json::from_value(row).unwrap();
        assert_eq!(missed.owner_checks, OwnerChecks::NotTried);
    }
}
