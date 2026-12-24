//! What can be wrong with a file that the manifest names.

use crate::stage::{damaged, empty_folder, good, read, refused};
use control::wiring::releases::MOST_BYTES;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

/// One of each kind: the app, a database change, the schema and a check.
const FILES: [&str; 4] = [
    "app/class-app-2.tar",
    "migrations/a-second.sql",
    "contract/schema.json",
    "checks/pupil.json",
];

/// Changes a file of a good release in its folder, and gets the reason.
async fn why(path: &str, change: impl FnOnce(&Path)) -> String {
    let releases = empty_folder();
    let folder = good().put(&releases);
    change(&folder.join(path));
    let why = damaged(&releases).await;
    assert!(why.contains(path), "it does not name {path}: {why}");
    why
}

#[tokio::test]
async fn a_file_that_is_not_there_or_is_another_one_is_named() {
    for path in FILES {
        why(path, |file| fs::remove_file(file).unwrap()).await;
        why(path, |file| {
            let mut bytes = fs::read(file).unwrap();
            bytes.push(b' ');
            fs::write(file, bytes).unwrap();
        })
        .await;
        why(path, |file| {
            fs::remove_file(file).unwrap();
            fs::create_dir(file).unwrap();
        })
        .await;
    }
}

/// Also one that leads to the right file: what it leads to can change, and is not in the folder.
#[tokio::test]
async fn a_link_is_refused_wherever_it_leads() {
    for path in FILES {
        why(path, |file| {
            let real = file.with_extension("real");
            fs::rename(file, &real).unwrap();
            symlink(&real, file).unwrap();
        })
        .await;
        // The folder around it, too. Any file in it can be the one that is named.
        let (around, _) = path.split_once('/').unwrap();
        why(around, |folder| {
            let real = folder.with_extension("real");
            fs::rename(folder, &real).unwrap();
            symlink(&real, folder).unwrap();
        })
        .await;
    }
    let releases = empty_folder();
    let folder = good().put(&releases);
    let (manifest, real) = (folder.join("release.json"), folder.join("real.json"));
    fs::rename(&manifest, &real).unwrap();
    symlink(&real, &manifest).unwrap();
    damaged(&releases).await;
}

/// The app itself may be larger, because we only hash it.
#[tokio::test]
async fn a_file_that_we_would_have_to_read_whole_has_a_limit() {
    let most = usize::try_from(MOST_BYTES).unwrap();
    let releases = empty_folder();
    let mut draft = good();
    draft.replace("migrations/a-second.sql", vec![b' '; most]);
    draft.replace("app/class-app-2.tar", vec![b' '; 3 * most]);
    draft.put(&releases);
    assert!(read(&releases, "release-2").await.is_ok(), "it just fits");

    let why = refused(|draft| draft.replace("migrations/a-second.sql", vec![b' '; most + 1])).await;
    assert!(why.contains("migrations/a-second.sql"), "{why}");
    // Spaces change nothing in a check, so only its size is wrong.
    let why = refused(|draft| {
        let mut check = draft.files["checks/pupil.json"].clone();
        check.resize(most + 1, b' ');
        draft.replace("checks/pupil.json", check);
    })
    .await;
    assert!(why.contains("checks/pupil.json"), "{why}");

    let releases = empty_folder();
    let folder = good().put(&releases);
    let file = folder.join("release.json");
    let mut manifest = fs::read(&file).unwrap();
    manifest.resize(most + 1, b' ');
    fs::write(folder.join("release.json"), &manifest).unwrap();
    let name = yours_core::ids::Hash::of(&manifest).to_string();
    fs::rename(&folder, releases.join(name)).unwrap();
    damaged(&releases).await;
}
