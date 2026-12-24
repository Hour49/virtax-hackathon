//! What a program without the feature `offline` says to somebody who gives it the offline profile. It is always
//! compiled, so that `cargo test` sees it, although the tests turn the feature on.

use std::path::Path;

/// The whole command to copy into a shell, with this profile.
pub fn offline_command(profile: &Path) -> String {
    let profile = quoted(&profile.to_string_lossy());
    format!("cargo run -p control --features offline -- {profile}")
}

/// Only what no shell reads as anything else stays without quotes.
fn quoted(word: &str) -> String {
    let is_plain = |one: char| one.is_ascii_alphanumeric() || "/._-".contains(one);
    if !word.is_empty() && word.chars().all(is_plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}
