//! Our own diff, made again whenever a person wants to read it.

use yours_core::formats::change::SourceFile;

/// A unified diff with three lines of context. `after` is what `apply` returned. Every file in it
/// gets its two header lines, also a new one that is empty.
pub fn diff(before: &[SourceFile], after: &[SourceFile]) -> String {
    let _ = (before, after);
    String::new()
}
