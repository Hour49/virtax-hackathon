//! What a program without the feature `offline` says to somebody who gives it the offline profile. It is always
//! compiled, so that `cargo test` sees it, although the tests turn the feature on.

use std::path::Path;

/// The whole command to copy into a shell, with this profile.
///
/// NOT BUILT YET: `tests/offline_command.rs` says what it has to be.
pub fn offline_command(_: &Path) -> String {
    String::new()
}
