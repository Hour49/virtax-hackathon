//! The release of an app package, as `releases/make --package` puts it into a folder (spec 10).

use crate::tree::{Tree, folder_of};
use crate::{damaged, read};
use control::wiring::package::AppPackage;
use control::wiring::releases::ReleaseFolder;
use serde_json::{Value, json};
use std::collections::BTreeSet;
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

/// The contract says itself what has another name, so a release can't say something else.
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

/// Both folders in the setting, and both releases in one folder.
#[tokio::test]
async fn release_2_of_the_team_app_has_the_next_contract_and_what_it_renames() {
    let tree = Tree::copy();
    let releases = tree.fill(&["--package", APP, "--package", "guests/team-app-v2"]);
    let folders = [APP, "guests/team-app-v2"].map(|app| tree.at(&format!("{app}/package")));
    let package = Arc::new(AppPackage::read_all(&folders).unwrap().unwrap());
    let ours = ReleaseFolder::new(releases.clone()).of(Some(package.clone()));
    let first = ours.release(&release("release-1")).await.unwrap();
    assert!(first.renames.is_empty() && first.migrations.is_empty());

    let second = ours.release(&release("release-2")).await.unwrap();
    assert_eq!(second.previous, Some(first.id));
    assert_eq!(
        (json!(second.contract), json!(second.keeps)),
        (json!(2), json!([1]))
    );
    let hash = package.contracts.newest().hash();
    let changes: Vec<_> = second.migrations.iter().map(|one| &one.sha256).collect();
    assert_eq!(changes, [&hash]);
    let renames = second.renames.iter().map(|line| {
        let ends = (line.from_contract.as_str(), line.to_contract.as_str());
        assert_eq!(ends, ("team-app-v1", "team-app-v2"));
        assert!(
            line.from == line.to && line.new_fields.is_empty(),
            "{line:?}"
        );
        (line.to.to_string(), json!(line.renamed_fields))
    });
    let renames: Vec<_> = renames.collect();
    let owner = json!({ "assignee": "owner" });
    let expected = ["tasks.list", "tasks.assign", "tasks.create"];
    assert_eq!(
        renames,
        expected.map(|name| (name.to_owned(), owner.clone()))
    );

    // Without the second folder, nobody here knows its contract.
    let why = damaged(read_its_second(&releases).await);
    assert_eq!(why, "we have no data contract 2");
}

async fn read_its_second(releases: &Path) -> Result<NewRelease, ReleaseError> {
    let releases = ReleaseFolder::new(releases.to_owned()).of(Some(package()));
    releases.release(&release("release-2")).await
}

/// An update compares the day of whoever a wish's check is about, so everybody in the package needs one.
#[test]
fn release_2_of_the_team_app_has_a_day_of_each_person_alone() {
    let releases = Tree::the_repo().at("guests/team-app-v2/package/releases");
    let facts = ReleaseFolder::new(releases).facts(&release("release-2"));
    let mut played = BTreeSet::new();
    for journey in facts.unwrap().journeys {
        let [scene] = journey.scenes.as_slice() else {
            panic!("{} has somebody else in it", journey.id)
        };
        assert!(played.insert(scene.person.to_string()), "{}", scene.person);
    }
    let data = Tree::the_repo().read("guests/team-app/package/data.json");
    let data: Value = serde_json::from_slice(&data).unwrap();
    let people = data["tables"]["people"].as_array().unwrap().iter();
    let people = people.map(|one| one["id"].as_str().unwrap().to_owned());
    assert_eq!(played, people.collect());
}

/// The change of the data follows from the contract, so the contract is the one migration (spec 10).
#[test]
fn release_2_of_the_team_app_names_its_contract_as_its_migration() {
    let tree = Tree::copy();
    let releases = tree.fill(&["--package", "guests/team-app-v2"]);
    let text = fs::read(folder_of(&releases, "release-2").join("release.json")).unwrap();
    let manifest: Value = serde_json::from_slice(&text).unwrap();
    let schema = &manifest["data_contract"]["schema"];
    let migration = json!({"id": "contract-2", "path": schema["path"], "sha256": schema["sha256"]});
    assert_eq!(manifest["migrations"], json!([migration]));
}
