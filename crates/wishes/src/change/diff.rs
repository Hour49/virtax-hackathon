//! Our own diff, made again whenever a person wants to read it.

use similar::TextDiff;
use yours_core::formats::change::SourceFile;

/// A unified diff with three lines of context. `after` is what `apply` returned. Every file in it
/// gets its two header lines, also a new one that is empty.
pub fn diff(before: &[SourceFile], after: &[SourceFile]) -> String {
    let mut text = String::new();
    for file in after {
        let (name, old) = match before.iter().find(|old| old.path == file.path) {
            Some(old) => (format!("a/{}", old.path), old.content.as_slice()),
            None => ("/dev/null".to_owned(), [].as_slice()),
        };
        // Lossy loses nothing here: `apply` changes only UTF-8.
        let [old, new] = [old, &file.content].map(String::from_utf8_lossy);
        text += &format!("--- {name}\n+++ b/{}\n", file.path);
        text += &TextDiff::from_lines(&old, &new).unified_diff().to_string();
    }
    text
}
