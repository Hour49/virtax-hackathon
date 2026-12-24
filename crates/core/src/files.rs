//! A change on files in memory.

use crate::formats::change::{Block, FilePath, MAX_CHANGE, SourceFile};
use crate::text::Text;
use std::borrow::Cow;
use std::collections::BTreeMap;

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
    let before: BTreeMap<_, _> = files
        .iter()
        .map(|file| (&file.path, Cow::from(&file.content)))
        .collect();
    let mut after = before.clone();
    for (number, block) in (1..).zip(blocks) {
        let (Block::Edit { file, .. } | Block::New { file, .. }) = block;
        let result = match (block, after.get(file)) {
            (Block::Edit { find, replace, .. }, Some(content)) => edit(content, find, replace),
            (Block::Edit { .. }, None) => Err(Misfit::Missing),
            (Block::New { content, .. }, None) => Ok(content.clone()),
            (Block::New { .. }, Some(_)) => Err(Misfit::Exists),
        };
        let content = result.map_err(|why| ApplyError {
            block: number,
            file: file.clone(),
            why,
        })?;
        after.insert(file, content.into_bytes().into());
    }
    after.retain(|path, content| before.get(path) != Some(content));
    let changed = after.into_iter().map(|(path, content)| SourceFile {
        path: path.clone(),
        content: content.into_owned(),
    });
    Ok(changed.collect())
}

/// What counts when two lines are compared, from strict to loose.
const LEVELS: [fn(&str) -> &str; 3] = [
    |line| line,
    |line| line.trim_end_matches([' ', '\t', '\n']),
    |line| line.trim_matches([' ', '\t', '\n']),
];

/// Replaces the one place that fits. A looser level is tried only if nothing fits at the one before.
fn edit(content: &[u8], find: &Text<MAX_CHANGE>, replace: &str) -> Result<String, Misfit> {
    let text = str::from_utf8(content)
        .ok()
        .filter(|text| !text.contains(['\r', '\0']))
        .filter(|text| text.is_empty() || text.ends_with('\n'))
        .ok_or(Misfit::Source)?;
    let find = find.as_str();
    let start = find.lines().map(str::trim).find(|line| !line.is_empty());
    let start = quote(start.unwrap_or_default());
    let lines = || text.split_inclusive('\n');
    for level in LEVELS {
        let have: Vec<&str> = lines().map(level).collect();
        let want: Vec<&str> = find.split_inclusive('\n').map(level).collect();
        // `windows` needs at least one line, and a `Text` is never empty.
        let mut places = (0..)
            .zip(have.windows(want.len()))
            .filter(|(_, place)| *place == want);
        match (places.next(), places.next()) {
            (None, _) => {}
            (Some((before, _)), None) => {
                let after = lines().skip(before + want.len());
                return Ok(lines().take(before).chain([replace]).chain(after).collect());
            }
            (Some(_), Some(_)) => return Err(Misfit::Ambiguous { start }),
        }
    }
    Err(Misfit::NoMatch { start })
}

/// What an error repeats of a text. A long line would flood the prompt.
pub fn quote(text: &str) -> String {
    text.chars().take(80).collect()
}
