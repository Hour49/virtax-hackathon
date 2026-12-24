//! From the files of a wish back to a `Change`. An old block can name a line that the release changed, so
//! the blocks of a wish that is carried over are always made anew.

#[cfg(test)]
mod tests;

use super::merge::Files;
use yours_core::formats::change::Change;
use yours_core::text::Invalid;

/// The change that makes these files out of those of the new parent: `New` for a file that is not there,
/// otherwise one `Edit` for each changed place, with 3, 10, 30 or all lines around it until its text to find
/// is there once. If that is more than a change can have, it is one block for each file.
///
/// An error: no block can do it, because in one of the files nothing is left to change, or the new parent
/// has nothing in it that a block could find.
pub(super) fn blocks(_: &Files, _: &Files) -> Result<Change, Invalid> {
    let what = "change, because nothing is written yet";
    Err(Invalid { what })
}
