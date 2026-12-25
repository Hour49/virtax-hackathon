//! The two releases of the class app, as `releases/make` puts them into a folder (spec 05, "The releases of
//! the class app"). Whether the owner's checks pass is in `release_checks/`, because it needs the real app.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod comparing;
mod facts;
mod labels;
mod tree;

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use tree::{MANIFESTS, Tree, read};
use yours_core::formats::release::AppSource;
use yours_core::ids::{Hash, ReleaseId};
use yours_core::ports::updates::{NewRelease, ReleaseError};

const IMAGE: &str = "registry.example/class-app@sha256:\
                     aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
/// What the data service runs, and what it proposes.
const CHANGE: &str = "crates/adapters/postgres/src/v2/change.sql";
const PROPOSED: &str = "crates/adapters/postgres/src/v2/renames.json";

fn damaged(release: Result<NewRelease, ReleaseError>) -> String {
    match release {
        Err(ReleaseError::Damaged { why }) => why,
        other => panic!("{other:?}"),
    }
}

/// Without the reasons, which are no part of the format.
fn proposed(tree: &Tree, path: &str) -> Vec<Value> {
    let mut all: Vec<Value> = serde_json::from_slice(&tree.read(path)).unwrap();
    for one in &mut all {
        one.as_object_mut().unwrap().remove("why").unwrap();
    }
    all
}

/// In the repo itself, so CI fails when somebody changes a file and forgets this.
#[test]
fn the_manifests_name_the_files_that_we_have() {
    Tree::the_repo().make(&["--check"]).unwrap();
}

#[test]
fn a_file_that_changed_since_is_named() {
    let changed = [
        "guests/class-app/pages/home.php",
        "guests/class-app/Dockerfile",
        "guests/class-app/.dockerignore",
        "guests/class-app-v2/lib/api.php",
        "guests/class-app-v2/config/php.ini",
        "guests/class-app-v2/public/app.css",
        "contracts/class-app-v1/schema.json",
        "guests/class-app-v2/stub/schema-v2.json",
        CHANGE,
    ];
    let tree = Tree::copy();
    tree.make(&["--check"]).unwrap();
    let before = MANIFESTS.map(|path| tree.read(path));
    for path in changed {
        let was = tree.read(path);
        tree.write(path, &[&was[..], b"\n"].concat());
        let said = tree.make(&["--check"]).unwrap_err();
        let release = usize::from(path.contains("v2"));
        assert!(said.contains(MANIFESTS[release]), "{path}: {said}");
        assert!(!said.contains(MANIFESTS[1 - release]), "{path}: {said}");
        tree.write(path, &was);
    }
    // One more file in the app, and one less.
    tree.write("guests/class-app/pages/new.php", b"<?php\n");
    tree.make(&["--check"]).unwrap_err();
    fs::remove_file(tree.at("guests/class-app/pages/new.php")).unwrap();
    fs::remove_file(tree.at("guests/class-app/pages/home.php")).unwrap();
    tree.make(&["--check"]).unwrap_err();
    assert_eq!(
        MANIFESTS.map(|path| tree.read(path)),
        before,
        "it looks only"
    );
}

#[test]
fn every_owners_check_counts() {
    let tree = Tree::copy();
    for path in MANIFESTS {
        let manifest: Value = serde_json::from_slice(&tree.read(path)).unwrap();
        let folder = path.strip_suffix("release.json").unwrap();
        let named = manifest["owner_checks"].as_array().unwrap().iter();
        let named: BTreeSet<_> = named.map(|one| one["path"].as_str().unwrap()).collect();
        let there = fs::read_dir(tree.at(&format!("{folder}checks"))).unwrap();
        let there = there.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let there: Vec<_> = there.map(|name| format!("checks/{name}")).collect();
        let there: BTreeSet<_> = there.iter().map(String::as_str).collect();
        assert_eq!(named, there, "a check that no manifest names runs nowhere");
        for check in named {
            let check = format!("{folder}{check}");
            let was = tree.read(&check);
            tree.write(&check, &[&was[..], b"\n"].concat());
            let said = tree.make(&["--check"]).unwrap_err();
            assert!(said.contains(path), "{check}: {said}");
            tree.write(&check, &was);
        }
    }
}

/// They run in one database, and the test of an old version looks for these texts on the pages of both apps.
#[test]
fn the_checks_write_no_text_twice_and_none_of_the_test_school() {
    let tree = Tree::the_repo();
    let mut written: Vec<String> = Vec::new();
    for path in MANIFESTS {
        let manifest: Value = serde_json::from_slice(&tree.read(path)).unwrap();
        let folder = path.strip_suffix("release.json").unwrap();
        for one in manifest["owner_checks"].as_array().unwrap() {
            let check = format!("{folder}{}", one["path"].as_str().unwrap());
            let check: Value = serde_json::from_slice(&tree.read(&check)).unwrap();
            let scenes = check["scenes"].as_array().unwrap().iter();
            let steps = scenes.flat_map(|scene| scene["steps"].as_array().unwrap());
            let fields = steps.filter_map(|step| step["submit"]["fields"].as_array());
            let texts = fields.flatten().filter(|field| {
                ["Title", "Instructions", "Work", "Message"]
                    .contains(&field["label"].as_str().unwrap())
            });
            written.extend(texts.map(|field| field["value"].as_str().unwrap().to_owned()));
        }
    }
    assert!(written.len() >= 10, "both releases save: {written:?}");
    let school = String::from_utf8(tree.read("contracts/seed.json")).unwrap();
    for (number, text) in written.iter().enumerate() {
        assert!(
            text.chars().count() >= 8,
            "too short to prove anything: {text}"
        );
        assert!(!school.contains(text), "in the test school: {text}");
        let mut others = written
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != number);
        assert!(
            others.all(|(_, other)| !other.contains(text)),
            "twice: {text}"
        );
    }
}

/// After a change, one call puts it right, and nothing else in the manifest is another.
#[test]
fn make_writes_the_hashes_and_leaves_the_rest() {
    let tree = Tree::copy();
    let before = MANIFESTS.map(|path| tree.read(path));
    tree.make(&[]).unwrap();
    assert_eq!(MANIFESTS.map(|path| tree.read(path)), before);

    let mut style = tree.read("guests/class-app/public/app.css");
    style.extend(b"\n");
    tree.write("guests/class-app/public/app.css", &style);
    tree.make(&[]).unwrap();
    tree.make(&["--check"]).unwrap();
    let [first, second] = MANIFESTS.map(|path| tree.read(path));
    assert_eq!(second, before[1]);
    let read = |text: &[u8]| serde_json::from_slice::<Value>(text).unwrap();
    let (mut first, mut was) = (read(&first), read(&before[0]));
    assert_ne!(first["app"]["sha256"], was["app"]["sha256"]);
    for one in [&mut first, &mut was] {
        one["app"]["sha256"] = json!("");
    }
    assert_eq!(first, was);
}

#[tokio::test]
async fn the_first_release_can_be_used() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let first = read(&releases, "release-1").await.unwrap();
    assert!(matches!(first.app, AppSource::Source { .. }), "{first:?}");
    assert_eq!(json!(first.contract), json!(1));
    assert!(first.migrations.is_empty() && first.keeps.is_empty() && first.renames.is_empty());
    assert_eq!(first.label_renames, []);
    assert!(!first.owner_checks.is_empty());
    assert_eq!(first.previous, None);
}

/// The owner of this project has read both renames of operations on 24 December 2026 (#124). This is red as long as
/// nobody has signed the new label (#144), and no update can start until then.
#[tokio::test]
async fn the_second_release_can_be_used_as_it_is_here() {
    let second = read(&Tree::copy().fill(&[]), "release-2").await.unwrap();
    assert_eq!(second.renames.len(), 2);
    // A wrong new text could belong to another field, and then a check of a wish would type into that one.
    let labels = second.label_renames.iter();
    let labels: Vec<_> = labels.map(|one| json!([one.from, one.to])).collect();
    assert_eq!(labels, [json!(["Deadline", "Due date and time"])]);
    assert_eq!(second.previous, Some(ReleaseId::new("release-1").unwrap()));
}

/// Nobody has read the two renames of operations and the new label, and nothing else is missing.
#[tokio::test]
async fn the_second_release_is_refused_until_a_person_has_read_every_rename() {
    let tree = Tree::copy();
    tree.nobody_has_read();
    let manifest =
        |tree: &Tree| -> Value { serde_json::from_slice(&tree.read(MANIFESTS[1])).unwrap() };
    for (list, path) in [
        ("operation_renames", PROPOSED),
        ("label_renames", labels::PROPOSED),
    ] {
        assert_eq!(manifest(&tree)[list], json!(proposed(&tree, path)));
    }
    damaged(read(&tree.fill(&[]), "release-2").await);

    tree.reads_rename(0);
    damaged(read(&tree.fill(&[]), "release-2").await);
    tree.reads_rename(1);
    damaged(read(&tree.fill(&[]), "release-2").await);
    labels::reads_label(&tree, 0);
    let second = read(&tree.fill(&[]), "release-2").await.unwrap();
    assert_eq!((second.renames.len(), second.label_renames.len()), (2, 1));
    assert_eq!(manifest(&tree)["previous"], json!("release-1"));
    assert_eq!(
        (json!(second.contract), json!(second.keeps)),
        (json!(2), json!([1]))
    );
    // The data service knows its change by the hash.
    let change = Hash::of(&tree.read(CHANGE));
    let changes: Vec<_> = second.migrations.iter().map(|one| &one.sha256).collect();
    assert_eq!(changes, [&change]);
}

#[test]
fn a_review_counts_only_for_what_was_read() {
    let tree = Tree::copy();
    tree.nobody_has_read();
    tree.reads_rename(0);
    tree.reads_rename(1);
    tree.make(&["--check"]).unwrap();
    let read = tree.read(MANIFESTS[1]);
    tree.make(&[]).unwrap();
    assert_eq!(tree.read(MANIFESTS[1]), read, "who has read it stays");

    let mut all: Vec<Value> = serde_json::from_slice(&tree.read(PROPOSED)).unwrap();
    all[1]["new_fields"] = json!({ "teacher_only": true });
    tree.write(PROPOSED, &serde_json::to_vec_pretty(&all).unwrap());
    let said = tree.make(&["--check"]).unwrap_err();
    assert!(said.contains(MANIFESTS[1]), "{said}");
    tree.make(&[]).unwrap();
    let manifest: Value = serde_json::from_slice(&tree.read(MANIFESTS[1])).unwrap();
    let renames = &manifest["operation_renames"];
    assert_eq!(renames[0]["reviewed_by"], json!("owner-1"));
    assert_eq!(
        renames[1],
        proposed(&tree, PROPOSED)[1],
        "nobody has read this one"
    );
}

/// What `tar` finds in the app of this release, and its bytes.
fn app_in(releases: &Path, id: &str) -> (BTreeSet<String>, Vec<u8>) {
    let folder = tree::folder_of(releases, id);
    let manifest: Value =
        serde_json::from_slice(&fs::read(folder.join("release.json")).unwrap()).unwrap();
    let app = folder.join(manifest["app"]["path"].as_str().unwrap());
    let listed = Command::new("tar").arg("-tf").arg(&app).output().unwrap();
    assert!(listed.status.success(), "{listed:?}");
    let listed = String::from_utf8(listed.stdout).unwrap();
    let files = listed.lines().filter(|line| !line.ends_with('/'));
    let files = files.map(|file| file.trim_start_matches("./").to_owned());
    (files.collect(), fs::read(app).unwrap())
}

#[test]
fn the_app_is_what_its_image_is_built_from() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    for (id, app) in [
        ("release-1", "guests/class-app"),
        ("release-2", "guests/class-app-v2"),
    ] {
        let mut wanted = BTreeSet::from(["Dockerfile".to_owned(), ".dockerignore".to_owned()]);
        for folder in ["config", "lib", "pages", "public"] {
            for file in fs::read_dir(tree.at(app).join(folder)).unwrap() {
                let name = file.unwrap().file_name().into_string().unwrap();
                wanted.insert(format!("{folder}/{name}"));
            }
        }
        assert_eq!(app_in(&releases, id).0, wanted, "{id}");
    }
}

/// Git keeps no dates and only one of the rights, so they differ between two computers.
#[test]
fn the_same_files_are_the_same_release_everywhere() {
    let (one, other) = (Tree::copy(), Tree::copy());
    let page = other.at("guests/class-app/pages/home.php");
    fs::set_permissions(&page, Permissions::from_mode(0o600)).unwrap();
    let file = fs::File::options().append(true).open(&page).unwrap();
    file.set_modified(std::time::UNIX_EPOCH).unwrap();
    other.make(&["--check"]).unwrap();
    let (one, other) = (one.fill(&[]), other.fill(&[]));
    for id in ["release-1", "release-2"] {
        assert!(app_in(&one, id).1 == app_in(&other, id).1, "{id}");
        let names = [&one, &other].map(|releases| {
            let folder = tree::folder_of(releases, id);
            folder.file_name().unwrap().to_owned()
        });
        assert_eq!(names[0], names[1]);
    }
}

/// Today `Fleet` makes a base only from an image.
#[tokio::test]
async fn an_image_can_stand_in_for_the_source() {
    let tree = Tree::copy();
    let image = format!("release-1={IMAGE}");
    let releases = tree.fill(&["--image", &image]);
    let first = read(&releases, "release-1").await.unwrap();
    assert_eq!(
        json!(first.app),
        json!({ "kind": "image", "reference": IMAGE })
    );
    let plain = read(&tree.fill(&[]), "release-1").await.unwrap();
    assert_eq!(
        first,
        NewRelease {
            app: first.app.clone(),
            ..plain
        }
    );
    tree.make(&["--check"]).unwrap();

    for wrong in ["release-1=class-app:latest", "release-3=IMAGE", "release-1"] {
        let wrong = wrong.replace("IMAGE", IMAGE);
        let into = tree.new_folder();
        let to = into.to_str().unwrap();
        tree.make(&["--to", to, "--image", &wrong]).unwrap_err();
        assert_eq!(fs::read_dir(&into).unwrap().count(), 0, "{wrong}");
    }
}

#[tokio::test]
async fn an_id_never_gets_other_content() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    let to = releases.to_str().unwrap();
    let names = || -> BTreeSet<_> {
        let all = fs::read_dir(&releases).unwrap();
        all.map(|entry| entry.unwrap().file_name()).collect()
    };
    let before = names();
    // And what the owner says about each app.
    assert_eq!(before.len(), 4);
    tree.make(&["--to", to]).unwrap();
    assert_eq!(names(), before);

    let image = format!("release-1={IMAGE}");
    let said = tree.make(&["--to", to, "--image", &image]).unwrap_err();
    assert!(said.contains("release-1"), "{said}");
    assert_eq!(names(), before);
    assert!(read(&releases, "release-1").await.is_ok());
}

/// Then it would put something into the folder that nobody has committed.
#[test]
fn an_old_manifest_goes_nowhere() {
    let tree = Tree::copy();
    let page = "guests/class-app/pages/home.php";
    let mut text = tree.read(page);
    text.extend(b"\n");
    tree.write(page, &text);
    let into = tree.new_folder();
    let said = tree.make(&["--to", into.to_str().unwrap()]).unwrap_err();
    assert!(said.contains(MANIFESTS[0]), "{said}");
    assert_eq!(fs::read_dir(&into).unwrap().count(), 0);
}
