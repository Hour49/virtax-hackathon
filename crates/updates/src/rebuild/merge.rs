//! The three-way merge: what the wish changed in the old app, in the new one.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use yours_core::formats::change::{FilePath, MAX_CHANGE};
use yours_core::ids::Hash;

/// Each file is compared twice, and two files of so many lines take some milliseconds.
const MOST_LINES: usize = 2_000;

/// The files of an app, or some of them.
pub(super) type Files = BTreeMap<FilePath, Vec<u8>>;

/// The app that the wish was built on, the same with the wish, and the one that it has to be on now.
pub(super) struct Apps {
    pub old: Files,
    pub with_wish: Files,
    pub new: Files,
}

/// A file that the merge can't bring along.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{file}: {why:?}")]
pub(super) struct DoesNotFit {
    pub file: FilePath,
    pub why: Why,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Why {
    /// It is not the one that was built and checked. `files_of` says that before, so no try ends here.
    NotAsBuilt,
    /// The release deleted or renamed it.
    Gone,
    MadeByBoth,
    /// Both changed the same lines or neighbouring ones, or a line would be lost or there too often.
    SamePlace,
    /// Not UTF-8, or with a CR or NUL, or without a line break at the end. No block can change it.
    NotText,
    /// A hostile version could keep us busy with a file that has very many lines, or very long ones.
    TooLong,
}

/// Every file of the wish as it has to be on the new parent: all of them, or none. `built` is what the build
/// says about them. What else is in the app with the wish, nobody has checked, so it stays behind.
pub(super) fn merge(built: &BTreeMap<FilePath, Hash>, apps: &Apps) -> Result<Files, DoesNotFit> {
    let one = |(file, hash): (&FilePath, &Hash)| match merge_file(file, hash, apps) {
        Ok(content) => Ok((file.clone(), content)),
        Err(why) => {
            let file = file.clone();
            Err(DoesNotFit { file, why })
        }
    };
    built.iter().map(one).collect()
}

fn merge_file(file: &FilePath, hash: &Hash, apps: &Apps) -> Result<Vec<u8>, Why> {
    let with_wish = apps.with_wish.get(file);
    let with_wish = with_wish.filter(|content| Hash::of(content) == *hash);
    let with_wish = short_text(with_wish.ok_or(Why::NotAsBuilt)?)?;
    let (old, new) = match (apps.old.get(file), apps.new.get(file)) {
        (Some(old), Some(new)) => (short_text(old)?, short_text(new)?),
        (Some(_), None) => return Err(Why::Gone),
        (None, Some(_)) => return Err(Why::MadeByBoth),
        // The wish made it.
        (None, None) => return Ok(with_wish.into()),
    };
    let merged = diffy::merge(old, with_wish, new).ok();
    let merged = merged.filter(|merged| adds_up(old, with_wish, new, merged));
    merged.map(String::into_bytes).ok_or(Why::SamePlace)
}

/// The rule of `contracts/change` for a file that a block can change.
pub(super) fn as_text(content: &[u8]) -> Option<&str> {
    let text = str::from_utf8(content).ok()?;
    let has_whole_lines = text.is_empty() || text.ends_with('\n');
    (has_whole_lines && !text.contains(['\r', '\0'])).then_some(text)
}

fn short_text(content: &[u8]) -> Result<&str, Why> {
    if content.len() > MAX_CHANGE {
        return Err(Why::TooLong);
    }
    let text = as_text(content).ok_or(Why::NotText)?;
    if text.lines().count() > MOST_LINES {
        return Err(Why::TooLong);
    }
    Ok(text)
}

/// Is each line there as often as with the wish, and as often more or less as the release has it more or
/// less than the old app? `diffy` takes only once what both did alike, and can bring a line back that the
/// wish deleted. It says nothing about either.
fn adds_up(old: &str, with_wish: &str, new: &str, merged: &str) -> bool {
    let mut off: HashMap<&str, i64> = HashMap::new();
    for (text, counts) in [(with_wish, 1), (new, 1), (old, -1), (merged, -1)] {
        for line in text.lines() {
            *off.entry(line).or_default() += counts;
        }
    }
    off.values().all(|off| *off == 0)
}
