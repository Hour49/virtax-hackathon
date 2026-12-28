//! Finished markup for the two places in the widget (spec 12) and for `/others`. Facts in, markup out.
//!
//! All of it is escaped, and there is no script, no style and no `id` in it. The forms work from every address of ours that
//! they stand on.

use yours_core::ids::VersionId;
use yours_core::version::WishWords;
use yours_sharing::opening::Standing;

/// Somebody else's change that this person could try.
#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    pub version: &'a VersionId,
    /// The name of the author.
    pub made_by: &'a str,
    pub words: &'a WishWords,
}

/// The place `others`: "Use it too?", then a line for each. `field` makes the hidden field for a deed. `None`: there is
/// nothing to show, so nothing stands there.
pub fn others(_lines: &[Line<'_>], _field: &dyn Fn(&str) -> String) -> Option<String> {
    not_built()
}

/// The place `share`, on the line of the person's own change that is in use. `None`: it can't be offered at all.
pub fn share(
    _version: &VersionId,
    _standing: Option<Standing>,
    _field: &dyn Fn(&str) -> String,
) -> Option<String> {
    not_built()
}

/// Until it is built.
#[allow(clippy::panic)]
fn not_built() -> ! {
    panic!("spec 13 is not built yet")
}
