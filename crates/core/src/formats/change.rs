//! The AI's code change: blocks that say what to find and what to put there (`contracts/change`).
//! Reading the text form and applying it is the job of `crates/wishes`.

use crate::text::{Few, Text, checked_text};
use serde::{Deserialize, Serialize};

checked_text! {
    /// A file of the app that a change may touch.
    FilePath, "file path", |text| {
        let Some((folder, rest)) = text.split_once('/') else { return false };
        let Some((name, kind)) = rest.rsplit_once('.') else { return false };
        text.len() <= 240
            && matches!(folder, "pages" | "lib" | "public")
            && matches!(kind, "php" | "css" | "html")
            && name.split('/').all(|part| {
                !part.is_empty()
                    && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            })
    };
}

/// The largest change in characters, over all its blocks.
pub const MAX_CHANGE: usize = 262_144;

/// All blocks of one change. Either all of them fit, or no file is changed.
pub type Change = Few<Block, 1, 32>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Block {
    /// `find` must match exactly one place.
    Edit {
        file: FilePath,
        find: Text<MAX_CHANGE>,
        replace: String,
    },
    /// The file must not exist yet.
    New { file: FilePath, content: String },
}

/// One whole file, as it is written into a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: FilePath,
    pub content: Vec<u8>,
}
