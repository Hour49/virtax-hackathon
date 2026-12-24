//! What can be wrong with a file that the manifest names.

use crate::stage::{app, damaged, empty_folder, good, read, refused};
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

/// The app itself may be larger, because it is never in the memory as a whole.
#[tokio::test]
async fn a_file_that_we_would_have_to_read_whole_has_a_limit() {
    let most = usize::try_from(MOST_BYTES).unwrap();
    let releases = empty_folder();
    let mut draft = good();
    draft.replace("migrations/a-second.sql", vec![b' '; most]);
    let large = vec![b'\n'; 3 * most];
    draft.replace("app/class-app-2.tar", app(&[("pages/home.php", &large)]));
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

/// A change of a wish is text with LF, and it can only be put into a file that has the same line ends.
#[tokio::test]
async fn a_text_file_of_the_app_with_other_line_ends_is_named() {
    let long = [vec![b'a'; 100_000], b"\r\n".to_vec()].concat();
    for (content, what) in [
        (&b"<?php\r\n// a-secret-word\r\n"[..], "CR"),
        (b"\r", "CR"),
        (b"one\ntwo\rthree\n", "CR"),
        // Nobody can read this letter as UTF-8, but it is a text.
        (b"Mar\xe3\r\n", "CR"),
        (&long, "CR"),
        (b"<?php\n// a-secret-word", "line end"),
        (b"a", "line end"),
    ] {
        for place in ["pages/wrong.php", "public/deep/in/it/wrong.css", "Wrong"] {
            let why = refused(|draft| {
                let files = [
                    ("lib/good.php", &b"<?php\n"[..]),
                    (place, content),
                    ("public/app.css", b"\n"),
                ];
                draft.replace("app/class-app-2.tar", app(&files));
            })
            .await;
            assert!(why.contains("app/class-app-2.tar"), "{why}");
            assert!(why.contains(place), "it does not name {place}: {why}");
            assert!(why.contains(what), "{why}");
        }
    }
}

#[tokio::test]
async fn an_empty_file_and_one_that_is_no_text_have_no_line_ends() {
    let releases = empty_folder();
    let mut draft = good();
    let mut picture = vec![b'\r'; 70_000];
    picture.push(0);
    let files = [
        ("public/empty.css", &b""[..]),
        ("public/picture.png", &picture),
        ("public/app.css", b"\n"),
    ];
    draft.replace("app/class-app-2.tar", app(&files));
    draft.put(&releases);
    read(&releases, "release-2").await.unwrap();
}

/// Then nobody has looked at its files.
#[tokio::test]
async fn an_app_that_is_no_whole_tar_is_refused() {
    let whole = app(&[("pages/home.php", &[b'\n'; 2000])]);
    let gzip = [b"\x1f\x8b".to_vec(), vec![7; 2000]].concat();
    for bytes in [
        vec![7; 1024],
        gzip,
        whole[..1024].to_vec(),
        Vec::new(),
        vec![0; 1024],
    ] {
        let why = refused(|draft| draft.replace("app/class-app-2.tar", bytes)).await;
        assert!(why.contains("app/class-app-2.tar"), "{why}");
        assert!(why.contains("tar with"), "{why}");
    }
}

/// The name comes from the file, so it can be anything.
#[tokio::test]
async fn a_name_in_the_app_is_shown_short_and_harmless() {
    let name = format!("pages/\u{1b}[31m{}", "long".repeat(200));
    let why = refused(|draft| {
        let files = [(name.as_str(), &b"\r"[..])];
        draft.replace("app/class-app-2.tar", app(&files));
    })
    .await;
    assert!(why.contains("pages/"), "{why}");
    assert!(!why.contains('\u{1b}'), "{why:?}");
}

/// The wrong file could be what somebody changed on the way, so the hash is what the reason is about.
#[tokio::test]
async fn the_hash_counts_before_the_line_ends() {
    let releases = empty_folder();
    let folder = good().put(&releases);
    let other = app(&[("pages/home.php", b"\r\n")]);
    fs::write(folder.join("app/class-app-2.tar"), other).unwrap();
    let why = damaged(&releases).await;
    assert!(why.contains("hash") && !why.contains("CR"), "{why}");
}
