//! From the files of a wish back to a `Change`. An old block can name a line that the release changed, so
//! the blocks of a wish that is carried over are always made anew.

#[cfg(test)]
mod tests;

use super::merge::{Files, as_text};
use diffy::{DiffOptions, Hunk, Line};
use yours_core::formats::change::{Block, Change, FilePath, MAX_CHANGE};
use yours_core::text::{Few, Invalid, Text};

/// So many lines around a changed place, until its text to find is there once.
const AROUND: [usize; 4] = [3, 10, 30, ALL];
const ALL: usize = usize::MAX;

/// As in `Change`. More places are not even tried, because each one searches the whole file.
const MOST_BLOCKS: usize = 32;

/// The change that makes these files out of those of the new parent: `New` for a file that is not there,
/// otherwise one `Edit` for each changed place, with 3, 10, 30 or all lines around it until its text to find
/// is there once. If that is more than a change can have, it is one block for each file.
///
/// An error: no block can do it, because in one of the files nothing is left to change, or the new parent
/// has nothing in it that a block could find. Or the change is larger than an answer of the AI can be.
pub(super) fn blocks(new: &Files, merged: &Files) -> Result<Change, Invalid> {
    change(new, merged, &AROUND).or_else(|_| change(new, merged, &[ALL]))
}

fn change(new: &Files, merged: &Files, around: &[usize]) -> Result<Change, Invalid> {
    let text = |content| {
        let what = "text with LF line ends";
        as_text(content).ok_or(Invalid { what })
    };
    let mut blocks = Vec::new();
    for (file, content) in merged {
        let wanted = text(content)?;
        let Some(there) = new.get(file) else {
            let (file, content) = (file.clone(), wanted.to_owned());
            blocks.push(Block::New { file, content });
            continue;
        };
        let there = text(there)?;
        let mut tries = around.iter();
        let edits = tries.find_map(|around| edits(file, there, wanted, *around));
        let what = "change of this file";
        blocks.extend(edits.ok_or(Invalid { what })?);
    }
    // The next question to the AI shows this change, and a hostile parent can have very long lines.
    if blocks.iter().map(bytes).sum::<usize>() > MAX_CHANGE {
        let what = "size of a change";
        return Err(Invalid { what });
    }
    Few::new(blocks)
}

fn bytes(block: &Block) -> usize {
    match block {
        Block::Edit { find, replace, .. } => find.as_str().len() + replace.len(),
        Block::New { content, .. } => content.len(),
    }
}

/// `None`: with so many lines around the places, a text to find is not there exactly once, or has only
/// blanks in it. Or there are no places, or too many.
fn edits(file: &FilePath, there: &str, wanted: &str, around: usize) -> Option<Vec<Block>> {
    let patch = DiffOptions::new()
        .set_context_len(around)
        .create_patch(there, wanted);
    let places = patch.hunks();
    if places.is_empty() || places.len() > MOST_BLOCKS {
        return None;
    }
    // Every block changes the file for the next one. With a line break before it, a text is only found at
    // the beginning of a line.
    let mut now = format!("\n{there}");
    let mut blocks = Vec::new();
    for place in places {
        let (find, replace) = sides(place);
        let text = format!("\n{find}");
        let first = now.find(&text)?;
        if now.rfind(&text) != Some(first) || find.trim().is_empty() {
            return None;
        }
        now = now.replacen(&text, &format!("\n{replace}"), 1);
        blocks.push(Block::Edit {
            file: file.clone(),
            find: Text::new(find).ok()?,
            replace,
        });
    }
    Some(blocks)
}

/// What stands at a place now, and what has to stand there.
fn sides(place: &Hunk<'_, str>) -> (String, String) {
    let (mut find, mut replace) = (String::new(), String::new());
    for line in place.lines() {
        match line {
            Line::Context(line) => {
                find.push_str(line);
                replace.push_str(line);
            }
            Line::Delete(line) => find.push_str(line),
            Line::Insert(line) => replace.push_str(line),
        }
    }
    (find, replace)
}
