//! The release of an app package, as `releases/make --package` puts it into a folder (spec 10).

use crate::tree::{Tree, folder_of};
use crate::{damaged, read};
use control::wiring::package::AppPackage;
use control::wiring::releases::ReleaseFolder;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use yours_core::ids::Hash;
use yours_core::ports::updates::{NewRelease, ReleaseError, Releases};
use yours_testkit::build::release;

const APP: &str = "guests/team-app";
const FIRST: &str = "guests/team-app/package/releases/release-1/release.json";

fn package() -> Arc<AppPackage> {
    let folder = Tree::the_repo().at("guests/team-app/package");
    Arc::new(AppPackage::read(&folder).unwrap())
}

async fn read_its(releases: &Path) -> Result<NewRelease, ReleaseError> {
    let releases = ReleaseFolder::new(releases.to_owned()).of(Some(package()));
    releases.release(&release("release-1")).await
}

#[tokio::test]
async fn control_reads_the_release_of_a_package_and_only_with_that_package() {
    let tree = Tree::copy();
    let releases = tree.fill(&["--package", APP]);
    let first = read_its(&releases).await.unwrap();
    assert_eq!((first.owner_checks.len(), first.migrations.len()), (3, 0));
    assert_eq!(json!(first.contract), json!(1));

    let of_the_class_app = read(&releases, "release-1").await;
    let why = damaged(of_the_class_app);
    assert_eq!(why, "it is not a release of class-app");
    let why = damaged(read_its(&tree.fill(&[])).await);
    assert_eq!(why, "it is not a release of team-app");
}

/// Otherwise the pages would speak another contract than the data service.
#[tokio::test]
async fn a_release_with_another_contract_than_the_package_is_refused() {
    let tree = Tree::copy();
    let path = "guests/team-app/package/contract.json";
    let changed = [&tree.read(path)[..], b"\n"].concat();
    tree.write(path, &changed);
    let said = tree.make(&["--check"]).unwrap_err();
    assert!(said.contains(FIRST), "{said}");
    tree.make(&[]).unwrap();
    let releases = tree.fill(&["--package", APP]);
    let why = damaged(read_its(&releases).await);
    assert!(why.contains("is not our schema"), "{why}");
}

/// A package has one contract, so there is no older one that a rename could lead from.
#[tokio::test]
async fn a_rename_in_the_release_of_a_package_is_refused() {
    let tree = Tree::copy();
    let releases = tree.fill(&["--package", APP]);
    let folder = folder_of(&releases, "release-1");
    let text = fs::read(folder.join("release.json")).unwrap();
    let mut manifest: Value = serde_json::from_slice(&text).unwrap();
    manifest["operation_renames"] = json!([{
        "from_contract": "team-app-v1", "to_contract": "team-app-v2",
        "from": "tasks.list", "to": "work.list", "kind": "read",
        "reviewed_by": "owner-1", "reviewed_at": "2026-12-28T12:00:00Z",
    }]);
    let text = serde_json::to_vec(&manifest).unwrap();
    fs::write(folder.join("release.json"), &text).unwrap();
    let name = Hash::of(&text).to_string();
    fs::rename(&folder, releases.join(name)).unwrap();
    let why = damaged(read_its(&releases).await);
    assert!(why.contains("the rename of tasks.list"), "{why}");
}
