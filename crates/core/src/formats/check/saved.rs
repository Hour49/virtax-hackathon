//! The check that belongs to a build. After an update it can look for a label by another text than the frozen one.

use super::{Check, Names, Scene, Step};
use crate::formats::release::LabelRename;
use crate::formats::{FormatOne, Label};
use crate::text::{Few, Invalid};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::iter::zip;
use std::mem;

/// The check as it was frozen, and the labels that have another text in the release of its build. The frozen one
/// never changes, and only this makes the one that runs.
///
/// It is written like the frozen check, with `labels` behind it if there are any. So a row and a hash from before
/// the first renamed label stay good.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct SavedCheck {
    saved: Check,
    /// From the frozen text to the one of the release. It has only what was put in.
    labels: BTreeMap<Label, Label>,
    /// It follows from the other two, so it is never stored.
    to_run: Check,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    version: FormatOne,
    names: Names,
    scenes: Few<Scene<Step>, 1, 10>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    labels: BTreeMap<Label, Label>,
}

/// Why there is no check for a release. The version can't move then. The owner reads this.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotForRelease {
    /// Two things on one page would have the same label.
    #[error("the new release has a label that this wish brought itself: \"{0}\"")]
    OwnLabel(Label),
    #[error("with the new labels, its check has more names than a check can have")]
    TooManyNames,
}

impl SavedCheck {
    /// What a runner gets: with the new texts, also in its names.
    pub fn to_run(&self) -> &Check {
        &self.to_run
    }

    /// As they were frozen. The AI gets these, so its question never shows that a label has another text.
    pub fn names(&self) -> &Names {
        &self.saved.names
    }

    /// What was put in, for the result.
    pub fn labels(&self) -> &BTreeMap<Label, Label> {
        &self.labels
    }

    /// For each step, in their order: the labels that it looks for and that have another text in `now`, as this check has
    /// them. `now` is this one for another release, so it has the same steps.
    pub fn renamed_in(&self, now: &Self) -> Vec<Vec<Label>> {
        let of_steps = |check: &Check| {
            let mut check = check.clone();
            let scenes = check.scenes.as_mut_slice().iter_mut();
            let steps = scenes.flat_map(|scene| scene.steps.as_mut_slice());
            let labels = steps.map(|step| {
                let labels = step.labels_looked_for().into_iter();
                labels.map(|label| label.clone()).collect::<Vec<_>>()
            });
            labels.collect::<Vec<_>>()
        };
        let steps = zip(of_steps(&self.to_run), of_steps(&now.to_run));
        let renamed = steps.map(|(before, now)| {
            let both = zip(before, now).filter(|(before, now)| before != now);
            both.map(|(before, _)| before).collect()
        });
        renamed.collect()
    }

    /// This check for the release that comes with this list. It is the same one if no step looks for a label of the
    /// app that has another text there. A label that the wish declares is its own, and keeps its text.
    pub fn for_release(&self, renames: &[LabelRename]) -> Result<Self, NotForRelease> {
        Self::with(self.saved.clone(), |frozen| {
            let before = self.labels.get(frozen);
            let text = before.unwrap_or(frozen);
            let rename = renames.iter().find(|rename| rename.from == *text);
            rename.map(|rename| &rename.to).or(before)
        })
    }

    /// `now` says which text a frozen label of the app has in the release, if it has another one. All of them are put
    /// in at once and from the frozen texts, because the new text of one can be the old text of another.
    fn with<'a>(
        saved: Check,
        now: impl Fn(&Label) -> Option<&'a Label>,
    ) -> Result<Self, NotForRelease> {
        let own = saved.names.labels.as_slice();
        let (mut to_run, mut labels) = (saved.clone(), BTreeMap::new());
        for label in to_run.labels_looked_for() {
            let new = now(label).filter(|new| *new != label);
            let Some(new) = new.filter(|_| !own.contains(label)) else {
                continue;
            };
            if own.contains(new) {
                return Err(NotForRelease::OwnLabel(new.clone()));
            }
            let frozen = mem::replace(label, new.clone());
            labels.insert(frozen, new.clone());
        }
        // The runner refuses a label that no list has.
        let names = own.iter().chain(labels.values()).cloned().collect();
        to_run.names.labels = Few::new(names).map_err(|_| NotForRelease::TooManyNames)?;
        Ok(Self {
            saved,
            labels,
            to_run,
        })
    }
}

/// As it is frozen, for the release that it was written for.
impl From<Check> for SavedCheck {
    fn from(check: Check) -> Self {
        Self {
            saved: check.clone(),
            labels: BTreeMap::new(),
            to_run: check,
        }
    }
}

impl From<SavedCheck> for Stored {
    fn from(SavedCheck { saved, labels, .. }: SavedCheck) -> Self {
        Self {
            version: saved.version,
            names: saved.names,
            scenes: saved.scenes,
            labels,
        }
    }
}

/// Labels that were never put into this check are an error. Then somebody has changed the row.
impl TryFrom<Stored> for SavedCheck {
    type Error = Invalid;
    fn try_from(stored: Stored) -> Result<Self, Invalid> {
        let labels = stored.labels;
        let saved = Check {
            version: stored.version,
            names: stored.names,
            scenes: stored.scenes,
        };
        let read = Self::with(saved, |frozen| labels.get(frozen)).ok();
        let read = read.filter(|read| read.labels == labels);
        read.ok_or(Invalid {
            what: "list of new labels",
        })
    }
}
