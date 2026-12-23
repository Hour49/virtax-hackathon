//! From the AI's reply to a `Change`.

use yours_core::formats::change::{Change, FilePath};

/// Why a reply is not a change. The text goes to the AI with its next try. Lines and blocks count
/// from 1, and `found` and `path` are cut to 80 characters.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("The reply is over 256 KiB. Make the change smaller.")]
    Size,
    #[error(
        "Line {line} of the reply is {found:?}, but {expected} belongs there. Reply with the change \
         only: no other words, no code fence, no blank line between blocks. Put \\ before a code line \
         that looks like a keyword."
    )]
    Syntax {
        line: usize,
        found: String,
        expected: &'static str,
    },
    #[error("The reply ends where {expected} belongs.")]
    CutOff { expected: &'static str },
    #[error(
        "Block {block}: {path:?} is not allowed. A change may touch .php, .css and .html files in \
         pages/, lib/ and public/, with only letters, digits, - and _ in their names."
    )]
    Path { block: usize, path: String },
    #[error("Block {block} ({file}): SEARCH has no text. A new file is made with NEW.")]
    EmptySearch { block: usize, file: FilePath },
    #[error("The change has {0} blocks. Allowed are 1 to 32.")]
    Blocks(usize),
    #[error("The change touches {0} files. At most 16 are allowed.")]
    Files(usize),
    #[error("The change has {0} lines of code. At most 2,000 are allowed.")]
    Lines(usize),
}

/// Reads the AI's whole reply. Every line of code in the change keeps its LF. The one after `DONE` may
/// be missing, because models stop after the last word.
pub fn parse(reply: &str) -> Result<Change, ParseError> {
    let _ = reply;
    Err(ParseError::Blocks(usize::MAX))
}
