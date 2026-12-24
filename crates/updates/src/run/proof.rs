//! A release can call a label something else, and the check of a wish finds its fields by their labels. So a new build gets
//! the check of the old one with the new texts.
//!
//! The list of a release can be wrong: the new app still has the old label on another page. So before a try whose check gets
//! a new text, the check as it was has to find nothing there (spec 05, "The proof").

use super::Updates;
use super::asking::is_silent;
use super::record::{Going, Halt};
use super::rounds::other_test;
use super::tries::build_of;
use std::iter::zip;
use yours_core::formats::Label;
use yours_core::formats::check::{FailureReason, SavedCheck};
use yours_core::formats::release::LabelRename;
use yours_core::ports::updates::NewRelease;
use yours_core::ports::versions::{CheckRun, LastFailure, StepRun};
use yours_core::serves::AppVersion;
use yours_core::version::VersionRecord;

/// What the check as it was says about the new app.
enum OldLabel {
    IsGone,
    IsThere(Label),
    /// Nobody knows.
    Unclear,
}

/// At each step that gets a new text it has to find nothing, if it comes that far. Only `NotFound` says so: with every other
/// answer, something on the page has the old label. What is missing after a step without an answer can be missing because of
/// that step, so nobody knows then. What comes after the last of these steps says nothing about a label.
fn old_label(run: &CheckRun, before: &SavedCheck, now: &SavedCheck) -> OldLabel {
    let labels = before.renamed_in(now);
    let last = labels.iter().rposition(|labels| !labels.is_empty());
    let asked = last.map_or(0, |last| last + 1);
    for (step, labels) in zip(&run.steps, &labels).take(asked) {
        match step {
            StepRun::Failed(failure) if is_silent(failure) => return OldLabel::Unclear,
            StepRun::Failed(failure) if failure.reason == FailureReason::NotFound => {}
            StepRun::NotReached => {}
            StepRun::Failed(_) | StepRun::Passed => {
                if let Some(label) = labels.first() {
                    return OldLabel::IsThere(label.clone());
                }
            }
        }
    }
    if run.steps.len() >= asked {
        OldLabel::IsGone
    } else {
        OldLabel::Unclear
    }
}

/// Such a reason is for the owner. The next question to the AI doesn't get it, because it would show the list. Our sentences
/// put each label into quotes.
pub(super) fn names_a_label(why: &LastFailure, list: &[LabelRename]) -> bool {
    let LastFailure::OtherTest { why } = why else {
        return false;
    };
    let mut labels = list.iter().flat_map(|entry| [&entry.from, &entry.to]);
    labels.any(|label| why.contains(&format!("\"{label}\"")))
}

impl Updates {
    /// The check of the new build that stands on `parent`. The inner `Err`: there is none, or the list of the release fits
    /// only half. That uses up the try, and nobody is asked for a build.
    pub(super) async fn new_check(
        &self,
        going: &mut Going,
        old: &VersionRecord,
        (release, parent): (&NewRelease, &AppVersion),
    ) -> Result<Result<SavedCheck, LastFailure>, Halt> {
        let build = build_of(old)?;
        let before = &build.check;
        // The list says what is new since the release before. An older check can mean something else by the same text.
        if build.release != going.record.from {
            return Ok(Ok(before.clone()));
        }
        let now = match before.for_release(&release.label_renames) {
            Ok(now) if now == *before => return Ok(Ok(now)),
            Ok(now) => now,
            Err(error) => return Ok(Err(other_test(error.to_string()))),
        };
        let asked = (before.to_run(), &old.family);
        let ran = self.run_without(&going.record, (release, parent), asked);
        let ran = ran.await?;
        let found = ran.map_or(OldLabel::Unclear, |run| old_label(&run, before, &now));
        match (found, parent) {
            (OldLabel::IsGone, _) => Ok(Ok(now)),
            (OldLabel::IsThere(label), _) => Ok(Err(other_test(format!(
                "the new app still has the label \"{label}\" where its check needs it"
            )))),
            // The steps come from the wish, and some end so each time. So this go counts if the new app has no trouble.
            (OldLabel::Unclear, AppVersion::Main) => Err(Halt::Unclear(format!(
                "the check of {} got no clear answer in the new app",
                old.id
            ))),
            // That one can do it on purpose, each time.
            (OldLabel::Unclear, AppVersion::Wish(_)) => {
                self.server_is_quick(going).await?;
                Ok(Err(other_test(
                    "its check got no clear answer in the wish that it is built on",
                )))
            }
        }
    }
}
