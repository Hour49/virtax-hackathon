//! Whoever starts the offline profile without the feature gets a command that they can copy.

use control::wiring::offline_command::offline_command;
use std::path::Path;

#[test]
fn the_command_has_the_feature_and_the_same_profile() {
    let profile = Path::new("apps/control/profiles/offline.json");
    let command = "cargo run -p control --features offline -- apps/control/profiles/offline.json";
    assert_eq!(offline_command(profile), command);
}

/// A shell would split the path at the space, or read the quote as the begin of something.
#[test]
fn a_path_that_a_shell_would_misread_is_quoted() {
    for (path, quoted) in [
        ("my profiles/offline.json", "'my profiles/offline.json'"),
        ("Ana's/offline.json", r"'Ana'\''s/offline.json'"),
        ("$HOME/offline.json", "'$HOME/offline.json'"),
    ] {
        let command = format!("cargo run -p control --features offline -- {quoted}");
        assert_eq!(offline_command(Path::new(path)), command);
    }
}
