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
    /// virtax refused the machine or the files. That can be our key, a full disk, or a link among the files.
    AppNotRead,
    /// The check of an earlier wish, on which this one is built.
    EarlierCheck,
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
                "We couldn't read the files of the app, because virtax refused it. It can be about our key, a full disk, \
                 or a file that is no normal one."
            }
            Self::EarlierCheck => {
                "The check of an earlier wish is gone, and this wish is built on that one."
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
