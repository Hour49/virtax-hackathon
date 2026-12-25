//! Labels that have another text in the second release. The app says which ones, `releases/make` puts them into
//! the manifest, and a person has to read them there (spec 05, "The releases of the class app").
//!
//! The entries are invented, in a copy of the repo. What our release really renames, only its owner says.

use crate::damaged;
use crate::tree::{MANIFESTS, Tree, folder_of, read};
use serde_json::{Value, json};
use std::fs;
use yours_core::formats::release::LabelError;
use yours_core::ids::Hash;

/// What the app says, each entry with its reason.
pub const PROPOSED: &str = "guests/class-app-v2/label-renames.json";
/// The same for the operations, from the data service.
const OPERATIONS: &str = "crates/adapters/postgres/src/v2/renames.json";
const CHECK: &str = "releases/release-2/checks/work.json";

fn propose(tree: &Tree, entries: &[(&str, &str)]) {
    let why = "It is the same field.";
    let entries = entries.iter();
    let entries = entries.map(|(from, to)| json!({ "from": from, "to": to, "why": why }));
    let all: Value = entries.collect();
    tree.write(PROPOSED, all.to_string().as_bytes());
}

/// A check of the owner fails now if one of these labels is not on the page. Otherwise the release would be
/// refused for that.
fn need(tree: &Tree, labels: &[&str]) {
    let mut check: Value = serde_json::from_slice(&tree.read(CHECK)).unwrap();
    for label in labels {
        let names = check["names"]["labels"].as_array_mut().unwrap();
        names.push(json!(label));
        let steps = check["scenes"][0]["steps"].as_array_mut().unwrap();
        steps.push(json!({ "expect_field": { "label": label, "value": "" } }));
    }
    tree.write(CHECK, check.to_string().as_bytes());
}

/// As its owner does it for a real entry: the new app doesn't have the old text, so no step of a check looks for it
/// any more. Otherwise the release would be refused for that.
fn rename_in_checks(tree: &Tree, entries: &[(&str, &str)]) {
    fn change(value: &mut Value, entries: &[(&str, &str)]) {
        match value {
            Value::Object(fields) => {
                for (key, value) in fields {
                    let new = entries.iter().find(|(old, _)| value == old);
                    match new.filter(|_| ["label", "button"].contains(&key.as_str())) {
                        Some((_, new)) => *value = json!(new),
                        None => change(value, entries),
                    }
                }
            }
            Value::Array(all) => all.iter_mut().for_each(|value| change(value, entries)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    for check in manifest(tree)["owner_checks"].as_array().unwrap() {
        let path = format!("releases/release-2/{}", check["path"].as_str().unwrap());
        let mut check: Value = serde_json::from_slice(&tree.read(&path)).unwrap();
        change(&mut check["scenes"], entries);
        tree.write(&path, check.to_string().as_bytes());
    }
}

fn manifest(tree: &Tree) -> Value {
    serde_json::from_slice(&tree.read(MANIFESTS[1])).unwrap()
}

/// As a person does it, with an editor.
pub fn reads_label(tree: &Tree, number: usize) {
    let mut manifest = manifest(tree);
    let entry = &mut manifest["label_renames"][number];
    entry["reviewed_by"] = json!("owner-1");
    entry["reviewed_at"] = json!("2026-12-24T12:00:00Z");
    tree.write(MANIFESTS[1], &serde_json::to_vec_pretty(&manifest).unwrap());
}

#[tokio::test]
async fn a_renamed_label_waits_for_a_person() {
    let tree = Tree::copy();
    propose(&tree, &[]);
    need(&tree, &["Headline"]);
    rename_in_checks(&tree, &[("Title", "Headline")]);
    tree.make(&[]).unwrap();
    tree.make(&["--check"]).unwrap();

    propose(&tree, &[("Title", "Headline")]);
    let said = tree.make(&["--check"]).unwrap_err();
    assert!(said.contains(MANIFESTS[1]), "{said}");
    assert!(said.contains(PROPOSED), "{said}");
    assert!(!said.contains(MANIFESTS[0]), "{said}");
    tree.make(&[]).unwrap();
    let entry = json!({ "from": "Title", "to": "Headline" });
    assert_eq!(manifest(&tree)["label_renames"], json!([entry]));
    damaged(read(&tree.fill(&[]), "release-2").await);

    reads_label(&tree, 0);
    let releases = tree.fill(&[]);
    read(&releases, "release-2").await.unwrap();
    // Without the list in this folder, every update would go on as if nothing had another name.
    let there = folder_of(&releases, "release-2").join("release.json");
    let there: Value = serde_json::from_slice(&fs::read(there).unwrap()).unwrap();
    assert_eq!(there, manifest(&tree));
}

#[tokio::test]
async fn a_review_of_a_label_counts_only_for_what_was_read() {
    let tree = Tree::copy();
    propose(&tree, &[("Title", "Headline"), ("Work", "What you did")]);
    need(&tree, &["Headline", "What you did", "Your work"]);
    // Also for the two entries below, so that only the review is missing there.
    let new = [
        ("Title", "Headline"),
        ("Work", "What you did"),
        ("Message", "Your work"),
    ];
    rename_in_checks(&tree, &new);
    tree.make(&[]).unwrap();
    let count = |tree: &Tree| manifest(tree)["label_renames"].as_array().map(Vec::len);
    assert_eq!(count(&tree), Some(2));
    reads_label(&tree, 0);
    reads_label(&tree, 1);
    let is_read = tree.read(MANIFESTS[1]);
    tree.make(&["--check"]).unwrap();
    tree.make(&[]).unwrap();
    assert_eq!(tree.read(MANIFESTS[1]), is_read, "who has read it stays");
    read(&tree.fill(&[]), "release-2").await.unwrap();

    // Another new text, and another label with the same new text.
    for (from, to) in [("Work", "Your work"), ("Message", "What you did")] {
        tree.write(MANIFESTS[1], &is_read);
        propose(&tree, &[("Title", "Headline"), (from, to)]);
        let said = tree.make(&["--check"]).unwrap_err();
        assert!(said.contains(MANIFESTS[1]), "{said}");
        tree.make(&[]).unwrap();
        let entries = &manifest(&tree)["label_renames"];
        assert_eq!(entries[0]["reviewed_by"], json!("owner-1"));
        assert_eq!(entries[1], json!({ "from": from, "to": to }));
        damaged(read(&tree.fill(&[]), "release-2").await);
    }

    // What nobody proposes any more is no part of the release, whoever has read it.
    tree.write(MANIFESTS[1], &is_read);
    propose(&tree, &[]);
    tree.make(&["--check"]).unwrap_err();
    tree.make(&[]).unwrap();
    assert_eq!(manifest(&tree).get("label_renames"), None);
}

/// Otherwise whoever changes the app could sign for the owner, and nobody could tell it from a real review.
#[test]
fn a_proposal_that_says_who_has_read_it_is_an_error() {
    let tree = Tree::copy();
    propose(&tree, &[("Title", "Headline"), ("Work", "What you did")]);
    tree.make(&[]).unwrap();
    // So that it has something to write.
    need(&tree, &["Headline"]);
    let manifests = || MANIFESTS.map(|path| tree.read(path));
    let before = manifests();
    let review = json!({ "reviewed_by": "owner-1", "reviewed_at": "2026-12-24T12:00:00Z" });
    for (path, another) in [(PROPOSED, "Headline"), (OPERATIONS, "assignments.schedule")] {
        let without = tree.read(path);
        for fields in [
            &["reviewed_by"][..],
            &["reviewed_at"],
            &["reviewed_by", "reviewed_at"],
        ] {
            let mut entries: Value = serde_json::from_slice(&without).unwrap();
            for field in fields {
                entries[1][*field] = review[*field].clone();
            }
            tree.write(path, entries.to_string().as_bytes());
            for arguments in [&["--check"][..], &[]] {
                let said = tree.make(arguments).unwrap_err();
                assert!(said.contains(path), "{said}");
                let texts = ["from", "to"].map(|side| entries[1][side].as_str().unwrap());
                assert!(texts.iter().all(|text| said.contains(text)), "{said}");
                assert!(!said.contains(another), "{said}");
            }
            assert_eq!(manifests(), before, "{path}: {fields:?}");
        }
        tree.write(path, &without);
    }
    tree.make(&[]).unwrap();
}

/// Release 2 has a new box "Only for the teacher" beside the field "Message", and a check of the owner uses both. So
/// the one is not a new name of the other.
#[tokio::test]
async fn a_label_that_our_app_still_has_was_not_renamed() {
    let tree = Tree::copy();
    propose(&tree, &[("Message", "Only for the teacher")]);
    tree.make(&[]).unwrap();
    reads_label(&tree, 0);
    let why = damaged(read(&tree.fill(&[]), "release-2").await);
    assert!(why.contains("Message"), "{why}");
    assert!(why.contains("Only for the teacher"), "{why}");
    assert!(
        why.contains(&LabelError::StillLookedFor.to_string()),
        "{why}"
    );
}

/// The folder of a release has the name of its hash. So the list must not leave a trace where there is none.
#[test]
fn without_a_renamed_label_the_manifest_stays_byte_for_byte() {
    let tree = Tree::copy();
    propose(&tree, &[]);
    // So that it has to write the manifest.
    need(&tree, &["Headline"]);
    tree.make(&[]).unwrap();
    let text = |path| String::from_utf8(tree.read(path)).unwrap();
    let without = MANIFESTS.map(text);
    assert_eq!(manifest(&tree).get("label_renames"), None);

    propose(&tree, &[("Title", "Headline")]);
    tree.make(&[]).unwrap();
    let with = MANIFESTS.map(text);
    assert_eq!(with[0], without[0]);
    assert_ne!(with[1], without[1]);

    propose(&tree, &[]);
    tree.make(&[]).unwrap();
    assert_eq!(MANIFESTS.map(text), without);
}

/// "There is no list" and "nobody can find it" are not the same.
#[test]
fn a_list_that_is_not_there_is_an_error() {
    let tree = Tree::copy();
    propose(&tree, &[]);
    tree.make(&[]).unwrap();
    tree.make(&["--check"]).unwrap();
    fs::remove_file(tree.at(PROPOSED)).unwrap();
    for arguments in [&["--check"][..], &[]] {
        let said = tree.make(arguments).unwrap_err();
        assert!(said.contains(PROPOSED), "{said}");
    }
}

/// Its owner has signed the second one. It guards what is so already.
#[test]
fn our_releases_go_into_their_folders_byte_for_byte() {
    let tree = Tree::copy();
    let releases = tree.fill(&[]);
    for (id, path) in ["release-1", "release-2"].into_iter().zip(MANIFESTS) {
        let ours = Tree::the_repo().read(path);
        let folder = folder_of(&releases, id);
        assert_eq!(fs::read(folder.join("release.json")).unwrap(), ours);
        let name = Hash::of(&ours).to_string();
        assert_eq!(folder.file_name(), Some(name.as_ref()), "{id}");
    }
}
