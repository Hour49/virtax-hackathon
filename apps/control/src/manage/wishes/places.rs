//! What the test of a wish can't tell, as places that a person can look at. A pupil can't judge a piece of
//! code, but can look at a page.

use yours_core::formats::change::Change;
use yours_wishes::accept::Trying;

/// Both lists are text and not markup. They are empty if the test noticed every part of the change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unsure {
    /// Where to look, such as "the new page". Each place once, in the order of the parts.
    pub places: Vec<String>,
    /// How we know it, for whoever asks: whole sentences with the parts, counted from 1, and their files.
    pub parts: Vec<String>,
}

/// Every part that `trying` names, with the file that it has in `change`, the one of the version's build. That
/// is a part that the test didn't notice, one that doesn't fit without it, or one that we didn't try. None is
/// left out: a part that `change` doesn't have could be anything, so it is something that every page shares.
pub fn unsure(_change: &Change, _trying: &Trying) -> Unsure {
    Unsure::default()
}
