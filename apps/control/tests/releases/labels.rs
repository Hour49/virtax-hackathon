//! A release can say that labels have another text now. The rules for that list are tested in `core`. This is
//! about what they are held against: the labels of our app, and every check in the folder.
//!
//! The texts are invented. A real entry has the name of the person who has read it, and no test writes one.

use crate::stage::{Draft, empty_folder, good, read, refused};
use serde_json::{Value, json};

/// What our app calls things before any wish.
const NAMES: &str = include_str!("../../../../contracts/check/app-names.json");

type Entry<'a> = (&'a str, &'a str);

/// As after somebody has read each entry.
fn rename(draft: &mut Draft, entries: &[Entry<'_>]) {
    let entries = entries.iter().map(|(from, to)| {
        json!({ "from": from, "to": to, "reviewed_by": "owner-1", "reviewed_at": "2026-12-23T12:00:00Z" })
    });
    draft.manifest["label_renames"] = entries.collect();
}

/// This check of the owner fails now if one of these labels is not on the page.
fn need(draft: &mut Draft, path: &'static str, labels: &[&str]) {
    let mut check: Value = serde_json::from_slice(&draft.files[path]).unwrap();
    for label in labels {
        let names = check["names"]["labels"].as_array_mut().unwrap();
        names.push(json!(label));
        let steps = check["scenes"][0]["steps"].as_array_mut().unwrap();
        steps.push(json!({ "expect_field": { "label": label, "value": "" } }));
    }
    draft.replace(path, check.to_string().into());
}

/// The other tests here only show something if a list that fits is taken.
#[tokio::test]
async fn every_label_of_our_app_can_be_renamed_and_every_check_counts() {
    let names: Value = serde_json::from_str(NAMES).unwrap();
    let old = names["labels"].as_array().unwrap().iter();
    let old: Vec<_> = old.map(|label| label.as_str().unwrap()).collect();
    let new: Vec<_> = old.iter().map(|label| format!("{label} now")).collect();
    let new: Vec<_> = new.iter().map(String::as_str).collect();
    let entries: Vec<_> = old.into_iter().zip(new.iter().copied()).collect();

    let releases = empty_folder();
    let mut draft = good();
    rename(&mut draft, &entries);
    let (some, others) = new.split_at(new.len() / 2);
    need(&mut draft, "checks/teacher.json", some);
    need(&mut draft, "checks/pupil.json", others);
    draft.put(&releases);
    read(&releases, "release-2").await.unwrap();
}

/// An update has nothing else to go by. Who has read an entry, and when, goes with it.
#[tokio::test]
async fn the_list_comes_out_as_the_owner_has_signed_it() {
    let releases = empty_folder();
    let mut draft = good();
    rename(
        &mut draft,
        &[("Work", "What you did"), ("Title", "Headline")],
    );
    let second = &mut draft.manifest["label_renames"][1];
    second["reviewed_by"] = json!("owner-2");
    second["reviewed_at"] = json!("2026-12-24T08:30:00Z");
    let new = ["What you did", "Headline"];
    need(&mut draft, "checks/teacher.json", &new);
    draft.put(&releases);
    let read = read(&releases, "release-2").await.unwrap();
    assert_eq!(json!(read.label_renames), draft.manifest["label_renames"]);
}

#[tokio::test]
async fn without_a_list_no_label_has_another_text() {
    let releases = empty_folder();
    good().put(&releases);
    let read = read(&releases, "release-2").await.unwrap();
    assert_eq!(read.label_renames, []);
}

#[tokio::test]
async fn a_list_that_does_not_fit_our_app_is_refused_and_named() {
    let lists: [&[Entry<'_>]; 6] = [
        // An invented text, a link and a heading: our app has no such label.
        &[("Subject", "Headline")],
        &[("Assignments", "Tasks")],
        &[("New assignment", "New task")],
        // It has the new one already.
        &[("Title", "Message")],
        &[("Title", "Headline"), ("Title", "Caption")],
        &[("Title", "Headline"), ("Work", "Headline")],
    ];
    for entries in lists {
        let why = refused(|draft| {
            let new: Vec<_> = entries.iter().map(|(_, to)| *to).collect();
            need(draft, "checks/teacher.json", &new);
            rename(draft, entries);
        })
        .await;
        let is_named = |(from, to): &Entry<'_>| why.contains(from) && why.contains(to);
        assert!(entries.iter().any(is_named), "{entries:?}: {why}");
    }
}

/// A wrong word in the list would show only in the wishes, and look like their fault.
#[tokio::test]
async fn a_new_text_that_no_check_of_the_owner_needs_is_refused_and_named() {
    let why = refused(|draft| {
        need(draft, "checks/pupil.json", &["Headline"]);
        rename(draft, &[("Title", "Headline"), ("Work", "What you did")]);
    })
    .await;
    assert!(
        why.contains("Work") && why.contains("What you did"),
        "{why}"
    );
}

/// It guards what the format does already.
#[tokio::test]
async fn a_renamed_label_that_nobody_has_read_is_refused() {
    for field in ["reviewed_by", "reviewed_at"] {
        let why = refused(|draft| {
            need(draft, "checks/teacher.json", &["Headline"]);
            rename(draft, &[("Title", "Headline")]);
            let entry = &mut draft.manifest["label_renames"][0];
            entry.as_object_mut().unwrap().remove(field).unwrap();
        })
        .await;
        assert!(why.contains("release.json"), "{why}");
    }
}
