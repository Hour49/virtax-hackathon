//! The suite for `Rebuild`.

use super::cases;
use std::sync::Arc;
use yours_core::formats::change::Block;
use yours_core::ports::versions::{Rebuild, RebuildError, RebuildOrder};

/// What `crates/wishes` tests by itself.
pub const NOT_PROVEN: [&str; 2] = [
    "the question holds the names of the check, and nothing that it expects",
    "the change fits the files of the new parent, and gives exactly `files`",
];

pub struct Setup {
    pub rebuild: Arc<dyn Rebuild>,
    /// The first try gives a change that breaks the format. The second one is fine.
    pub order: RebuildOrder,
}

/// Runs every case.
pub async fn run(make: impl AsyncFn() -> Setup) {
    cases! { make;
        a_broken_answer_is_an_error_and_the_next_try_is_new
    }
}

async fn a_broken_answer_is_an_error_and_the_next_try_is_new(setup: Setup) {
    let first = setup.rebuild.rebuild(&setup.order).await;
    assert!(matches!(first, Err(RebuildError::NotUsable { .. })));
    let second = RebuildOrder {
        try_number: 2,
        ..setup.order
    };
    let rebuilt = setup.rebuild.rebuild(&second).await.unwrap();
    let blocks = rebuilt.change.as_slice().iter();
    let named: Vec<_> = blocks
        .map(|block| match block {
            Block::Edit { file, .. } | Block::New { file, .. } => file,
        })
        .collect();
    // The caller publishes them as they are, so none of them may be missing or come from somewhere else.
    assert!(!rebuilt.files.is_empty());
    assert!(rebuilt.files.iter().all(|file| named.contains(&&file.path)));
    assert!(!rebuilt.made_by.model.is_empty() && !rebuilt.made_by.prompt_version.is_empty());
}
