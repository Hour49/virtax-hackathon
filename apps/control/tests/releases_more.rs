//! What whoever built the reading of releases found on the way. The tests that came first are in
//! `releases/`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// Shared with those tests, and not all of it is needed here.
#[allow(dead_code)]
#[path = "releases/stage.rs"]
mod stage;

use stage::{damaged, empty_folder, good, read};
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use yours_core::ports::updates::ReleaseError;

/// It may be the one that was asked for, and it can be read again later. "Damaged" would stop the update
/// for good.
#[tokio::test]
async fn while_a_folder_cannot_be_read_nothing_is_missing_or_damaged() {
    let releases = empty_folder();
    let its = good().put(&releases);
    // Nobody knows in which order the folders come, so there are damaged ones before it and after it.
    for number in 0..20 {
        let broken = releases.join(format!("broken-{number}"));
        fs::create_dir(&broken).unwrap();
        fs::write(broken.join("release.json"), "no JSON").unwrap();
    }

    fs::set_permissions(&its, Permissions::from_mode(0o000)).unwrap();
    let not_now = read(&releases, "release-2").await;
    fs::set_permissions(&its, Permissions::from_mode(0o700)).unwrap();
    assert!(
        matches!(not_now, Err(ReleaseError::Failed { .. })),
        "{not_now:?}"
    );
    assert!(read(&releases, "release-2").await.is_ok());
}

/// What it leads to can change, and is not in the folder.
#[tokio::test]
async fn a_link_to_a_release_is_no_release() {
    let (releases, elsewhere) = (empty_folder(), empty_folder());
    let its = good().put(&elsewhere);
    symlink(&its, releases.join(its.file_name().unwrap())).unwrap();
    damaged(&releases).await;
}
