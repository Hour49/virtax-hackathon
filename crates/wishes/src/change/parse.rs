//! From the AI's reply to a `Change`.

use std::collections::BTreeSet;
use std::str::SplitTerminator;
use yours_core::formats::change::{Block, Change, FilePath, MAX_CHANGE};
use yours_core::text::Text;

// `Change` itself limits the number of blocks.
const MAX_FILES: usize = 16;
const MAX_LINES: usize = 2_000;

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
    if reply.len() > MAX_CHANGE {
        return Err(ParseError::Size);
    }
    let mut lines = Lines {
        rest: reply.split_terminator('\n'),
        read: 0,
        code_lines: 0,
    };
    lines.keyword("CHANGE 1")?;
    let mut blocks = Vec::new();
    while let Some(block) = lines.block(blocks.len() + 1)? {
        blocks.push(block);
    }
    if let Some(line) = lines.rest.next() {
        lines.read += 1;
        return Err(lines.wrong(line, "the end of the reply"));
    }

    // The totals are known only now, so a mistake in any line is named before them.
    let count = blocks.len();
    let change = Change::new(blocks).map_err(|_| ParseError::Blocks(count))?;
    let files: BTreeSet<_> = change
        .as_slice()
        .iter()
        .map(|(Block::Edit { file, .. } | Block::New { file, .. })| file)
        .collect();
    if files.len() > MAX_FILES {
        return Err(ParseError::Files(files.len()));
    }
    if lines.code_lines > MAX_LINES {
        return Err(ParseError::Lines(lines.code_lines));
    }
    Ok(change)
}

/// The reply, read line by line.
struct Lines<'a> {
    rest: SplitTerminator<'a, char>,
    /// How many lines are read. This is also the number of the last one.
    read: usize,
    /// How many of them are code.
    code_lines: usize,
}

impl<'a> Lines<'a> {
    /// `expected` is what belongs there.
    fn next(&mut self, expected: &'static str) -> Result<&'a str, ParseError> {
        let line = self.rest.next().ok_or(ParseError::CutOff { expected })?;
        self.read += 1;
        if line.contains(['\r', '\0']) {
            return Err(self.wrong(line, "a line without CR and NUL"));
        }
        Ok(line)
    }

    /// The error for the last line that was read.
    fn wrong(&self, line: &str, expected: &'static str) -> ParseError {
        ParseError::Syntax {
            line: self.read,
            found: quote(line),
            expected,
        }
    }

    fn keyword(&mut self, keyword: &'static str) -> Result<(), ParseError> {
        let line = self.next(keyword)?;
        if line == keyword {
            Ok(())
        } else {
            Err(self.wrong(line, keyword))
        }
    }

    /// The next block, or `None` at `DONE`. `block` is its number.
    fn block(&mut self, block: usize) -> Result<Option<Block>, ParseError> {
        let expected = "FILE, NEW or DONE";
        let line = self.next(expected)?;
        let allowed = |path| {
            FilePath::new(path).map_err(|_| ParseError::Path {
                block,
                path: quote(path),
            })
        };
        if let Some(path) = line.strip_prefix("FILE ") {
            let file = allowed(path)?;
            self.keyword("SEARCH")?;
            let find = Text::new(self.code("REPLACE")?).ok();
            let Some(find) = find.filter(|find| !find.as_str().trim().is_empty()) else {
                return Err(ParseError::EmptySearch { block, file });
            };
            let replace = self.code("END")?;
            Ok(Some(Block::Edit {
                file,
                find,
                replace,
            }))
        } else if let Some(path) = line.strip_prefix("NEW ") {
            let file = allowed(path)?;
            self.keyword("CONTENT")?;
            let content = self.code("END")?;
            Ok(Some(Block::New { file, content }))
        } else if line == "DONE" {
            Ok(None)
        } else {
            Err(self.wrong(line, expected))
        }
    }

    /// The lines of code up to the keyword `end`, without the `\` that escapes a line.
    fn code(&mut self, end: &'static str) -> Result<String, ParseError> {
        let mut code = String::new();
        loop {
            let line = self.next(end)?;
            if line == end {
                return Ok(code);
            }
            if is_keyword(line) {
                return Err(self.wrong(line, end));
            }
            let unescaped = line
                .strip_prefix('\\')
                .filter(|rest| rest.starts_with('\\') || is_keyword(rest));
            code.push_str(unescaped.unwrap_or(line));
            code.push('\n');
            self.code_lines += 1;
        }
    }
}

/// In code, such a line needs a `\` before it.
fn is_keyword(line: &str) -> bool {
    matches!(
        line,
        "CHANGE 1" | "SEARCH" | "REPLACE" | "CONTENT" | "END" | "DONE"
    ) || line.starts_with("FILE ")
        || line.starts_with("NEW ")
}

/// What an error repeats of a text. A long line would flood the prompt.
pub(super) fn quote(text: &str) -> String {
    text.chars().take(80).collect()
}
