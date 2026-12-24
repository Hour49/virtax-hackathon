//! The check from the moment on in which it cannot change any more.

use super::NotUsable;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;
use yours_core::formats::Label;
use yours_core::formats::check::{Action, Check, Failure, FailureReason, LinkTarget, Names, Step};
use yours_core::ids::PersonId;
use yours_core::ports::versions::{CheckRun, CheckWorth, StepRun};

/// A check that the AI proposes. It counts only once it has failed without the wish.
pub(super) struct Draft {
    pub says: String,
    pub check: Check,
}

impl Draft {
    /// The run is one without the wish.
    pub(super) fn is_useful(&self, run: &CheckRun) -> Result<(), NotUsable> {
        let failed = |is_it: fn(FailureReason) -> bool| {
            run.steps.iter().find_map(|step| match step {
                StepRun::Failed(failure) if is_it(failure.reason) => Some(failure),
                StepRun::Failed(_) | StepRun::Passed | StepRun::NotReached => None,
            })
        };
        let why = match run.without_the_wish(&self.check) {
            CheckWorth::Useful => return Ok(()),
            CheckWorth::Ambiguous => {
                let twice = failed(|reason| reason == FailureReason::AmbiguousTarget);
                format!(
                    "{}: more than one thing on the page fits. Say where with \"within\", or choose a \
                     name that is there once.",
                    twice.map(place).unwrap_or_default()
                )
            }
            CheckWorth::ProvesNothing => {
                let nothing = "On the app as it is now, no expectation fails, so the test proves \
                               nothing.";
                // No expectation failed, so this is an action.
                match failed(|reason| reason != FailureReason::NotFound) {
                    None => nothing.to_owned(),
                    Some(failure) => format!(
                        "{nothing} {} ({}) failed there with {}, and what comes after it does not \
                         count: expect the new thing before you use it.",
                        place(failure),
                        word(failure.operation),
                        word(failure.reason)
                    ),
                }
            }
        };
        Err(NotUsable(why))
    }
}

pub(super) fn place(failure: &Failure) -> String {
    let (scene, step) = (u64::from(failure.scene), u64::from(failure.step));
    format!("Scene {scene}, step {step}")
}

/// A name as the documents write it, such as `invalid_field_value`.
fn word(name: impl Serialize) -> String {
    json!(name).as_str().unwrap_or_default().to_owned()
}

/// A check that failed without the wish, twice and for the same reasons. From then on it stays as it
/// is, and it can be read:
///
/// ```
/// # use yours_core::formats::check::{Check, Names};
/// # use yours_wishes::build::FrozenCheck;
/// fn read(frozen: &FrozenCheck) -> (&Names, &Check, &str) {
///     (frozen.names(), frozen.check(), frozen.says())
/// }
/// ```
///
/// Nobody can change it:
/// ```compile_fail,E0616
/// # use yours_wishes::build::FrozenCheck;
/// fn change(frozen: &mut FrozenCheck) {
///     frozen.says.clear();
/// }
/// ```
///
/// Nobody can make one by hand:
/// ```compile_fail,E0451
/// # use yours_wishes::build::FrozenCheck;
/// fn make(old: FrozenCheck) -> FrozenCheck {
///     FrozenCheck { ..old }
/// }
/// ```
///
/// And no text becomes one:
/// ```compile_fail,E0277
/// # use yours_wishes::build::FrozenCheck;
/// fn parse(text: &str) -> serde_json::Result<FrozenCheck> {
///     serde_json::from_str(text)
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FrozenCheck {
    says: String,
    check: Check,
    look_at: Option<Label>,
}

impl FrozenCheck {
    /// Takes the draft away. Both runs are without the wish and must agree: each step passed in both,
    /// failed for the same reason, or was not reached. So the second one is worth as much as the first.
    ///
    /// `is_like_author`: this test person has the role of whoever made the wish.
    pub(super) fn freeze(
        draft: Draft,
        is_like_author: impl Fn(&PersonId) -> bool,
        first: &CheckRun,
        second: &CheckRun,
    ) -> Result<Self, NotUsable> {
        draft.is_useful(first)?;
        let scenes = (1..).zip(draft.check.scenes.as_slice());
        let places = scenes.flat_map(|(scene, one)| {
            let steps = 1..=one.steps.as_slice().len();
            steps.map(move |step| (scene, step))
        });
        let is_same = |runs: (&StepRun, &StepRun)| match runs {
            (StepRun::Passed, StepRun::Passed) | (StepRun::NotReached, StepRun::NotReached) => true,
            (StepRun::Failed(one), StepRun::Failed(other)) => one.reason == other.reason,
            _ => false,
        };
        let mut both = places.zip(first.steps.iter().zip(&second.steps));
        if let Some(((scene, step), _)) = both.find(|(_, runs)| !is_same(*runs)) {
            let scene: u8 = scene;
            let why = format!(
                "Two runs on the same app gave different results at scene {scene}, step {step}. \
                 Expect only what is the same every time."
            );
            return Err(NotUsable(why));
        }
        let Draft { says, check } = draft;
        let look_at = new_on_the_first_page(&check, first, is_like_author);
        Ok(Self {
            says,
            check,
            look_at,
        })
    }

    /// For the question about the code. It never gets the check.
    pub fn names(&self) -> &Names {
        &self.check.names
    }

    pub fn check(&self) -> &Check {
        &self.check
    }

    /// What the check tries, for the person.
    pub fn says(&self) -> &str {
        &self.says
    }

    /// `Checked::look_at`.
    pub fn look_at(&self) -> Option<&Label> {
        self.look_at.as_ref()
    }
}

/// The link of the first scene that proves one (spec 04, "Where the new thing is"). `run` is without the wish.
fn new_on_the_first_page(
    check: &Check,
    run: &CheckRun,
    is_like_author: impl Fn(&PersonId) -> bool,
) -> Option<Label> {
    let mut steps = run.steps.iter();
    check.scenes.as_slice().iter().find_map(|scene| {
        // The run has the steps of all scenes in one row. Each scene takes its own, also if it proves nothing.
        let one = scene.steps.as_slice();
        let ran: Vec<&StepRun> = steps.by_ref().take(one.len()).collect();
        let [
            Step::Do(Action::Open(page)),
            Step::Do(Action::Follow(LinkTarget::Link { link, within: None })),
            ..,
        ] = one
        else {
            return None;
        };
        let was_missing = matches!(
            ran.get(1),
            Some(StepRun::Failed(failure)) if failure.reason == FailureReason::NotFound
        );
        let is_named = check.names.links.as_slice().contains(link);
        let is_proved =
            page.as_str() == "/" && is_like_author(&scene.person) && is_named && was_missing;
        is_proved.then(|| link.clone())
    })
}

/// The only other way to one: from the done step that froze it. With `Deserialize`, any text could
/// become one.
pub(super) fn from_done_step<'de, D: Deserializer<'de>>(step: D) -> Result<FrozenCheck, D::Error> {
    #[derive(Deserialize)]
    struct Stored {
        says: String,
        check: Check,
        /// Wishes from before 24 December 2026 don't have it.
        #[serde(default)]
        look_at: Option<Label>,
    }
    let Stored {
        says,
        check,
        look_at,
    } = Stored::deserialize(step)?;
    Ok(FrozenCheck {
        says,
        check,
        look_at,
    })
}
