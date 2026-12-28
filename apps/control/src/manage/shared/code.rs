//! The code change of a version, as the owner reads it before their yes (spec 13, rule 2).

use yours_core::formats::change::Change;

/// The whole change as markup: each file by its name, style files too, and all of its text, however long. In an edit both
/// what goes and what comes. **Each character that nobody sees (`text::is_never_seen`), and each control character but tab and
/// line end, stands there as its number, such as `U+202E`,** or the owner reads other code than the one that runs.
pub fn whole(_change: &Change) -> String {
    not_built()
}

/// Until it is built.
#[allow(clippy::panic)]
fn not_built() -> ! {
    panic!("spec 13 is not built yet")
}
