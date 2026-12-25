//! Why a wish has ended so that the owner has to look at it, as a choice from this list.
//!
//! The `why` beside it can quote what the AI wrote, a page or virtax, so it is shown nowhere and goes into no log.
//! These words are ours.

use serde::{Deserialize, Serialize};

/// It is stored with the end of the wish. A name that is in use never changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForOwner {
    /// The wish ended before 24 December 2026, when this list came.
    #[default]
    NotStored,
    /// We have them, but the AI can't get them: too large, or one is no plain text.
    AppFiles,
    /// The main app has started, and its files can't be read. If it doesn't start, the wish waits.
    AppNotRead,
    /// The check of an earlier wish, on which this one is built.
    EarlierCheck,
    /// A version below the one that this wish is built on.
    BelowIsGone,
    /// The stored change of a version below no longer makes the files that its build names.
    BelowHasOtherFiles,
    /// Each update would test this wish with the checks of all of them.
    TooManyBelow,
    /// The main app started in each test world, and worked in none of them with the files of the wishes below.
    BelowDoesNotWork,
    /// The check itself is at fault.
    CheckNotUsable,
    /// The last code had something else in a place where the check types.
    NoTextField,
    /// More than one thing on the page fits a step of the check.
    MoreThanOneFits,
    /// virtax refused something for the trial.
    Refused,
    /// The version passed its check, and its clean point can't be made.
    DoesNotStart,
    /// The version made again is not the one that passed the check.
    OtherFiles,
}

impl ForOwner {
    /// For the log and for the owner's page. No word in it comes from outside.
    #[must_use]
    pub fn says(self) -> &'static str {
        match self {
            Self::NotStored => "No reason was stored for this wish.",
            Self::AppFiles => {
                "The AI can't get the files of the app: they are too large, or one of them is not plain text."
            }
            Self::AppNotRead => {
                "We couldn't read the files of the app: one of them is a link, for example, or virtax refused it."
            }
            Self::EarlierCheck => {
                "The check of an earlier wish is gone, and this wish is built on that one."
            }
            Self::BelowIsGone => "It is built on earlier wishes, and one of them is gone.",
            Self::BelowHasOtherFiles => {
                "It is built on earlier wishes, and one of them doesn't make its files any more."
            }
            Self::TooManyBelow => {
                "At most 32 wishes can stand on each other, and this would be one more."
            }
            Self::BelowDoesNotWork => {
                "It is built on earlier wishes, and the app doesn't work with them any more."
            }
            Self::CheckNotUsable => "The check of the wish can't be used.",
            Self::NoTextField => {
                "In the last try, the check had to type into something that is not a text field."
            }
            Self::MoreThanOneFits => {
                "In the last try, more than one thing on a page fitted a step of the check."
            }
            Self::Refused => "It passed its check, but virtax refused a step before the trial.",
            Self::DoesNotStart => "It passed its check, but it didn't start for the trial.",
            Self::OtherFiles => {
                "It passed its check, but made again for the trial it had other files."
            }
        }
    }
}
