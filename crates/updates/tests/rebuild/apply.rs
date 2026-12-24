//! What the blocks of a change make. `updates` can't use the `apply` of `wishes`, not even in tests. This one
//! is stricter: a text to find has to be there to the letter.

use std::collections::BTreeMap;
use yours_core::formats::change::{Block, Change, FilePath};

pub type Files = BTreeMap<FilePath, Vec<u8>>;

/// Every file that is another one after these blocks, in their order. An error says which rule of
/// `contracts/change` a block breaks.
pub fn apply(files: &Files, change: &Change) -> Result<Files, String> {
    let mut after = files.clone();
    for block in change.as_slice() {
        let (Block::Edit { file, .. } | Block::New { file, .. }) = block;
        let made = match (block, after.get(file)) {
            (Block::New { content, .. }, None) => whole_lines(content)?.to_owned(),
            (Block::New { .. }, Some(_)) => return Err(format!("{file} is there already")),
            (Block::Edit { .. }, None) => return Err(format!("{file} is not there")),
            (Block::Edit { find, replace, .. }, Some(text)) => {
                let text = str::from_utf8(text).map_err(|error| format!("{file}: {error}"))?;
                edit(text, whole_lines(find.as_str())?, whole_lines(replace)?)
                    .map_err(|why| format!("{file}: {why}"))?
            }
        };
        after.insert(file.clone(), made.into_bytes());
    }
    after.retain(|path, content| files.get(path) != Some(content));
    Ok(after)
}

fn whole_lines(text: &str) -> Result<&str, String> {
    if text.is_empty() || text.ends_with('\n') {
        Ok(text)
    } else {
        Err(format!("{text:?} ends in the middle of a line"))
    }
}

fn edit(text: &str, find: &str, replace: &str) -> Result<String, String> {
    if find.trim().is_empty() {
        return Err("a text to find has only blanks".to_owned());
    }
    let have: Vec<&str> = text.split_inclusive('\n').collect();
    let want: Vec<&str> = find.split_inclusive('\n').collect();
    let places = (0..).zip(have.windows(want.len()));
    let places: Vec<usize> = places
        .filter(|(_, place)| *place == want)
        .map(|(at, _)| at)
        .collect();
    let [at] = places[..] else {
        return Err(format!("{find:?} is there {} times", places.len()));
    };
    let (before, rest) = have.split_at(at);
    let after = rest.split_at(want.len()).1;
    Ok(before.concat() + replace + &after.concat())
}
