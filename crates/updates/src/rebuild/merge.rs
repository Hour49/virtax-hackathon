//! The three-way merge: what the wish changed in the old app, in the new one.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use yours_core::formats::change::FilePath;
use yours_core::ids::Hash;

/// The files of an app, or some of them.
pub(super) type Files = BTreeMap<FilePath, Vec<u8>>;

/// What three machines say is in them. A hostile version can say anything.
pub(super) struct Apps {
    #[cfg_attr(test, expect(dead_code))] // Until the code is written.
    pub old: Files,
    pub with_wish: Files,
    pub new: Files,
}

/// A file that the merge can't bring along.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct DoesNotFit {
    pub file: FilePath,
    pub why: Why,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Why {
    /// The machine with the wish doesn't have it as it was built and checked.
    NotAsBuilt,
    /// The release deleted or renamed it.
    Gone,
    MadeByBoth,
    /// Both changed the same lines or neighbouring ones, or a line would be lost or there too often.
    SamePlace,
    /// Not UTF-8, or with a CR or NUL, or without a line break at the end. No block can change it.
    NotText,
    /// A hostile version could keep us busy with a file that has very many lines.
    TooLong,
}

/// Every file of the wish as it has to be on the new parent: all of them, or none. `built` is what the build
/// says about them. What else the machine with the wish has, nobody has checked, so it stays behind.
pub(super) fn merge(_: &BTreeMap<FilePath, Hash>, _: &Apps) -> Result<Files, DoesNotFit> {
    Ok(Files::new())
}
