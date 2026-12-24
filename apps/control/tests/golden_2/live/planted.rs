//! The mistakes that we planted in answers of the AI (`evidence/golden-2/planted`). `plant.py` puts each into the last
//! block of the change. Only a build that has it gets a no from the owner: one that the AI has repaired has it no more.

use yours_core::formats::change::{Block, Change};
use yours_wishes::change::parse;

/// The mistake in a kept answer, given as the text of its file.
pub fn mistake_in(answer: &str) -> Block {
    let answer: serde_json::Value = serde_json::from_str(answer).unwrap();
    let change = parse(answer["text"].as_str().unwrap()).unwrap();
    change.as_slice().last().unwrap().clone()
}

/// Does this change put the mistake into the same file, also with more around it?
pub fn has(change: &Change, mistake: &Block) -> bool {
    let Block::Edit { file, replace, .. } = mistake else {
        panic!("a planted mistake replaces something")
    };
    change.as_slice().iter().any(|block| match block {
        Block::Edit {
            file: other,
            replace: text,
            ..
        }
        | Block::New {
            file: other,
            content: text,
        } => other == file && text.contains(replace.trim()),
    })
}
