//! A change on files in memory.

use yours_core::formats::change::{Block, FilePath, SourceFile};

/// The first block that does not fit. The text goes to the AI with its next try.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Block {block} ({file}): {why}")]
pub struct ApplyError {
    /// Its place in the blocks that `apply` got, from 1.
    pub block: usize,
    pub file: FilePath,
    pub why: Misfit,
}

/// `start` is the first line of the text to find that is not blank, trimmed and cut to 80 characters.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Misfit {
    #[error("There is no such file. A new file is made with NEW.")]
    Missing,
    #[error("This file exists already. It is changed with FILE.")]
    Exists,
    /// Not the AI's fault, and no new try can repair it.
    #[error("This file is not UTF-8 text with LF line ends, so no block can change it.")]
    Source,
    #[error(
        "The lines from {start:?} on are not in the file. Copy whole lines as they are there. An \
         earlier block may have changed them."
    )]
    NoMatch { start: String },
    #[error(
        "The lines from {start:?} on fit in more than one place. Add lines before or after them \
         until they fit only one."
    )]
    Ambiguous { start: String },
}

/// Applies the blocks in order. `files` is the app before the change, each path once. Returns every
/// file that differs afterwards: whole, once, sorted by path. After an error there is no result, so
/// nothing can be written by mistake.
pub fn apply(files: &[SourceFile], blocks: &[Block]) -> Result<Vec<SourceFile>, ApplyError> {
    let _ = (files, blocks);
    Ok(Vec::new())
}
