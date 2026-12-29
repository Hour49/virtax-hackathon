//! Reading the owner's releases from a folder (spec 05, "Where a release comes from").
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod files;
mod labels;
mod stage;

use control::wiring::releases::ReleaseFolder;
use serde_json::{Value, json};
use stage::{SCHEMA_1, SECRET, damaged, empty_folder, good, proposed, read, refused};
use std::fs;
use yours_core::formats::release::AppSource;
use yours_core::ports::updates::{ReleaseError, Releases};
use yours_testkit::build::release;

#[tokio::test]
async fn a_release_comes_whole_and_in_order() {
    let releases = empty_folder();
    let draft = good();
    draft.put(&releases);
    let read = read(&releases, "release-2").await.unwrap();
    assert_eq!(read.id, release("release-2"));
    let AppSource::Source { path, .. } = &read.app else {
        panic!("{:?}", read.app)
    };
    assert_eq!(path.as_str(), "app/class-app-2.tar");
    assert_eq!(json!(read.migrations), draft.manifest["migrations"]);
    let checks = ["checks/teacher.json", "checks/pupil.json"];
    let checks = checks.map(|path| serde_json::from_slice::<Value>(&draft.files[path]).unwrap());
    assert_eq!(json!(read.owner_checks), json!(checks));
    assert_eq!(json!(read.contract), json!(2));
    assert_eq!(json!(read.keeps), json!([1]));
    // Who has read them stays in the release: the comparison asks nobody.
    let mut renames = draft.manifest["operation_renames"].clone();
    for rename in renames.as_array_mut().unwrap() {
        let rename = rename.as_object_mut().unwrap();
        let review = ["reviewed_by", "reviewed_at"].map(|field| rename.remove(field));
        assert!(review.iter().all(Option::is_some));
    }
    assert_eq!(json!(read.renames), renames);
}

/// It has no release before it and no database change, and its app is an image.
#[tokio::test]
async fn the_first_release_can_be_read_too() {
    let releases = empty_folder();
    let mut first = good();
    let image = format!("registry.example/class-app@sha256:{}", "a".repeat(64));
    first.manifest["app"] = json!({ "kind": "image", "reference": image });
    first.manifest["id"] = json!("release-1");
    first.manifest["previous"] = Value::Null;
    first.manifest["migrations"] = json!([]);
    first.manifest["operation_renames"] = json!([]);
    first.replace("contract/schema.json", SCHEMA_1.into());
    first.manifest["data_contract"]["version"] = json!(1);
    first.manifest["data_contract"]["keeps"] = json!([]);
    first.put(&releases);
    good().put(&releases);
    let read_first = read(&releases, "release-1").await.unwrap();
    assert_eq!(json!(read_first.contract), json!(1));
    assert_eq!(
        (read_first.migrations.len(), read_first.keeps.len()),
        (0, 0)
    );
    assert_eq!(read(&releases, "release-2").await.unwrap().keeps.len(), 1);
}

/// The run asks again after a restart, and before each round.
#[tokio::test]
async fn it_is_read_again_each_time() {
    let folder = empty_folder();
    let its = good().put(&folder);
    let releases = ReleaseFolder::new(folder.to_owned());
    let id = release("release-2");
    let first = releases.release(&id).await.unwrap();
    assert_eq!(releases.release(&id).await.unwrap(), first);
    fs::write(its.join("checks/pupil.json"), "{}").unwrap();
    let changed = releases.release(&id).await;
    assert!(matches!(changed, Err(ReleaseError::Damaged { .. })));
}

/// "Missing" stops an update, and makes old versions unsafe. So it has to be sure.
#[tokio::test]
async fn only_a_folder_that_was_read_can_miss_a_release() {
    let releases = empty_folder();
    good().put(&releases);
    fs::write(releases.join("README.md"), "The releases of the class app").unwrap();
    fs::create_dir(releases.join("nothing-in-it")).unwrap();
    let missing = read(&releases, "release-3").await;
    assert_eq!(missing, Err(ReleaseError::Missing));

    let not_there = read(&releases.join("not-there"), "release-2").await;
    assert!(
        matches!(not_there, Err(ReleaseError::Failed { .. })),
        "{not_there:?}"
    );
    let no_folder = read(&releases.join("README.md"), "release-2").await;
    assert!(
        matches!(no_folder, Err(ReleaseError::Failed { .. })),
        "{no_folder:?}"
    );
}

/// It may be the one that was asked for.
#[tokio::test]
async fn a_manifest_that_says_nothing_can_be_the_missing_one() {
    for text in [
        String::new(),
        SECRET.to_owned(),
        format!("{{\"no\": \"{SECRET}\"}}"),
    ] {
        let releases = empty_folder();
        let its = good().put(&releases);
        fs::write(its.join("release.json"), text).unwrap();
        damaged(&releases).await;
    }
}

/// The name says exactly which release it is.
#[tokio::test]
async fn a_folder_with_another_name_than_its_manifest_is_refused() {
    for name in ["release-2".to_owned(), "0".repeat(64)] {
        let releases = empty_folder();
        good().put_as(&releases, &name);
        damaged(&releases).await;
    }
    // Somebody changed the manifest, and left the name.
    let releases = empty_folder();
    let its = good().put(&releases);
    let manifest = fs::read_to_string(its.join("release.json")).unwrap();
    let changed = manifest.replace("policy-2", "policy-3");
    assert_ne!(changed, manifest);
    fs::write(its.join("release.json"), changed).unwrap();
    damaged(&releases).await;
}

#[tokio::test]
async fn one_id_is_never_two_releases() {
    let releases = empty_folder();
    good().put(&releases);
    let mut other = good();
    other.manifest["policy_revision"] = json!("policy-3");
    other.put(&releases);
    let why = damaged(&releases).await;
    assert!(why.contains("release-2"), "{why}");
}

#[tokio::test]
async fn a_broken_folder_of_another_release_does_no_harm() {
    let releases = empty_folder();
    good().put(&releases);
    let mut other = good();
    other.manifest["id"] = json!("release-3");
    let broken = other.put(&releases);
    fs::write(broken.join("checks/pupil.json"), "{}").unwrap();
    let nothing = releases.join("1".repeat(64));
    fs::create_dir(&nothing).unwrap();
    fs::write(nothing.join("release.json"), "no JSON").unwrap();
    assert!(read(&releases, "release-2").await.is_ok());
}

/// The rules of `contracts/release/README.md` that look at more than one field.
#[tokio::test]
async fn a_manifest_that_contradicts_itself_is_refused() {
    refused(|draft| draft.manifest["previous"] = json!("release-2")).await;
    refused(|draft| draft.manifest["migrations"][1]["id"] = json!("first")).await;
    refused(|draft| {
        let first = draft.manifest["migrations"][0].clone();
        let second = &mut draft.manifest["migrations"][1];
        *second = first;
        second["id"] = json!("second");
    })
    .await;
    refused(|draft| {
        let first = draft.manifest["owner_checks"][0].clone();
        draft.manifest["owner_checks"][1] = first;
    })
    .await;
    for keeps in [json!([2]), json!([3]), json!([1, 1])] {
        refused(|draft| draft.manifest["data_contract"]["keeps"] = keeps).await;
    }
    refused(|draft| draft.manifest[SECRET] = json!(SECRET)).await;
}

/// Each app would speak another contract than the data service then.
#[tokio::test]
async fn the_contract_is_one_that_we_have_with_our_schema() {
    let why = refused(|draft| {
        draft.manifest["data_contract"]["version"] = json!(3);
        draft.manifest["operation_renames"] = json!([]);
    })
    .await;
    assert!(why.contains('3'), "{why}");
    let why = refused(|draft| draft.replace("contract/schema.json", SCHEMA_1.into())).await;
    assert!(why.contains("contract/schema.json"), "{why}");
    refused(|draft| {
        let more = format!(
            "{}\n",
            String::from_utf8_lossy(&draft.files["contract/schema.json"])
        );
        draft.replace("contract/schema.json", more.into());
    })
    .await;
}

#[tokio::test]
async fn an_owners_check_has_to_be_a_check() {
    for text in [
        SECRET.to_owned(),
        format!("{{\"{SECRET}\": 1}}"),
        String::new(),
    ] {
        let why = refused(|draft| draft.replace("checks/pupil.json", text.into())).await;
        assert!(why.contains("checks/pupil.json"), "{why}");
    }
}

#[tokio::test]
async fn a_rename_that_nobody_has_read_is_refused() {
    refused(|draft| draft.manifest["operation_renames"] = json!(proposed())).await;
    for field in ["reviewed_by", "reviewed_at"] {
        refused(|draft| {
            let rename = &mut draft.manifest["operation_renames"][0];
            rename.as_object_mut().unwrap().remove(field);
        })
        .await;
    }
}

/// Against the contracts that we really have.
#[tokio::test]
async fn a_rename_with_a_wrong_name_is_refused_and_named() {
    let changes = [
        ("from", json!("assignments.make"), "assignments.make"),
        ("to", json!("assignments.plan"), "assignments.plan"),
        ("renamed_fields", json!({ "dedline": "due_at" }), "dedline"),
        ("renamed_fields", json!({ "deadline": "due" }), "due"),
        ("new_fields", json!({ "colour": 1 }), "colour"),
        ("new_fields", json!({ "title": "" }), "title"),
    ];
    for (field, value, named) in changes {
        let why = refused(|draft| draft.manifest["operation_renames"][0][field] = value).await;
        assert!(why.contains(named), "{named}: {why}");
    }
}
