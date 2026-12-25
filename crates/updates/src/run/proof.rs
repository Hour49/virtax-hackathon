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
use yours_core::formats::check::{
    Action, Check, Expectation, FailureReason, Field, FormTarget, SavedCheck, Scene, Step, Submit,
    Target,
};
use yours_core::formats::release::LabelRename;
use yours_core::ports::updates::NewRelease;
use yours_core::ports::versions::{CheckRun, LastFailure, StepRun};
use yours_core::serves::AppVersion;
use yours_core::text::Few;
use yours_core::version::VersionRecord;

/// What the check as it was says about the new app.
enum OldLabel {
    IsGone,
    IsThere(Label),
    /// Nobody knows.
    Unclear,
}

/// What the new app is asked, and for each step the label that it answers for.
struct Proof {
    check: Check,
    labels: Vec<Option<Label>>,
}

impl Proof {
    /// The check as it was, and in front of each form in which a label gets a new text the same form with this label alone.
    /// A form ends at the first thing that is wrong, and in the whole one that can be something else: a choice, a field or a
    /// button that only the wish brings. The whole one is reached only if the label was found alone, so it says nothing new.
    /// It stays, because a later step can open what was typed there. `None`: with these steps it is too long for a check.
    fn of(before: &SavedCheck, now: &SavedCheck) -> Option<Self> {
        let was = before.to_run();
        let mut renamed = before.renamed_in(now).into_iter();
        let (mut scenes, mut labels) = (Vec::new(), Vec::new());
        for Scene { person, steps } in was.scenes.as_slice() {
            let mut asked = Vec::new();
            for step in steps.as_slice() {
                // Of several in one form, the first.
                let label = renamed.next()?.into_iter().next();
                if let (Step::Do(Action::Submit(form)), Some(label)) = (step, &label) {
                    asked.push(Step::Do(Action::Submit(with_only(label, form)?)));
                    labels.push(Some(label.clone()));
                }
                asked.push(step.clone());
                labels.push(label);
            }
            scenes.push(Scene {
                person: person.clone(),
                steps: Few::new(asked).ok()?,
            });
        }
        let check = Check {
            version: was.version,
            names: was.names.clone(),
            scenes: Few::new(scenes).ok()?,
        };
        Some(Self { check, labels })
    }

    /// A step that answers for a label has to find nothing, if the check comes that far. Only `NotFound` says so. If something
    /// is there twice that need not be the label, the step says nothing. With every other answer, something on the page has the
    /// old label. What is missing after a step without an answer can be missing because of that step, so nobody knows then.
    /// What comes after the last of these steps says nothing about a label.
    fn says(&self, run: &CheckRun) -> OldLabel {
        let last = self.labels.iter().rposition(Option::is_some);
        let asked = last.map_or(0, |last| last + 1);
        let scenes = self.check.scenes.as_slice().iter();
        let steps = scenes.flat_map(|scene| scene.steps.as_slice());
        for (ran, (step, label)) in zip(&run.steps, zip(steps, &self.labels)).take(asked) {
            match ran {
                StepRun::Failed(failure) if is_silent(failure) => return OldLabel::Unclear,
                StepRun::Failed(failure) if failure.reason == FailureReason::NotFound => {}
                // Two rows or two forms, and not the label.
                StepRun::Failed(failure)
                    if failure.reason == FailureReason::AmbiguousTarget
                        && !matches!(label, Some(label) if twice_is_the_label(step, label)) => {}
                StepRun::NotReached => {}
                StepRun::Failed(_) | StepRun::Passed => {
                    if let Some(label) = label {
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
}

/// This form, and in it only the first thing that has this label.
fn with_only(label: &Label, form: &Submit) -> Option<Submit> {
    let mut fields = form.fields.as_slice().iter();
    let field = fields.find(|field| field.label == *label);
    let button = form.button.as_ref();
    let button = button.filter(|button| field.is_none() && *button == label);
    Some(Submit {
        form: form.form.clone(),
        fields: Few::new(field.into_iter().cloned().collect()).ok()?,
        button: button.cloned(),
    })
}

/// Is the label there for sure if this step finds something twice? Not if it looks for a row before it (`within`), or for a form
/// by its heading, its ID or another label: these can be there twice, too. A label that finds the form itself is there,
/// whatever comes after it.
fn twice_is_the_label(step: &Step, label: &Label) -> bool {
    match step {
        Step::Do(action) => matches!(
            action,
            Action::Submit(Submit {
                form: FormTarget::Label {
                    label: found_by,
                    within: None,
                },
                ..
            }) if found_by == label
        ),
        Step::Expect(expectation) => matches!(
            expectation,
            Expectation::ExpectField(Field { within: None, .. })
                | Expectation::ExpectText {
                    target: Target::Label { within: None, .. },
                    ..
                }
                | Expectation::ExpectAbsent {
                    target: Target::Label { within: None, .. },
                    ..
                }
        ),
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
        let mut found = OldLabel::Unclear;
        if let Some(proof) = Proof::of(before, &now) {
            let asked = (&proof.check, &old.family);
            let ran = self.run_without(&going.record, parent, asked);
            if let Some(run) = ran.await? {
                found = proof.says(&run);
            }
        }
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
