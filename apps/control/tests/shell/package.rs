//! `control` with an app package in place of the class app (spec 10), on the fakes.

use crate::school::{ask, between};
use control::frame::{FORM_ID, SIGN_IN, StartSteps, TestPerson};
use control::manage::shared::{OTHERS, SHARING};
use control::shell::data::{KEY_HEADER, MACHINE_HEADER};
use control::shell::settings::{Outside, Problem, Settings, SettingsError};
use control::shell::site::Site;
use control::wiring::package::{AppPackage, Hosted};
use control::wiring::{Parts, WiringError, connect};
use http::Request;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::TempDir;
use yours_access::ActivePage;
use yours_core::access::Role;
use yours_core::formats::release::{AssetPath, Migration, MigrationId};
use yours_core::ids::RequestId;
use yours_core::ports::live::ReleaseState;
use yours_core::serves::World;
use yours_testkit::build::{Visitor, release};
use yours_testkit::live::FakeLive;
use yours_testkit::updates::FakeReleases;

const OFFLINE: &str = include_str!("../../profiles/offline.json");
const LIVE: &str = include_str!("../../profiles/live.json");
const FILES: [&str; 4] = ["contract.json", "data.json", "names.json", "about.md"];

fn team_app() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guests/team-app/package")
}

fn settings(profile: &str, more: &[(&str, Value)]) -> Result<Settings, SettingsError> {
    let mut fields: Map<String, Value> = serde_json::from_str(profile).unwrap();
    let more = more.iter().cloned();
    fields.extend(more.map(|(field, value)| (field.to_owned(), value)));
    let secret = |_: &str| Some("synthetic-secret-for-tests-0123456789".into());
    Settings::read(&Value::Object(fields).to_string(), &secret)
}

async fn starts(folder: &Path) -> Result<Parts, WiringError> {
    let settings = settings(OFFLINE, &[("package", json!(folder))]).unwrap();
    connect(&settings, 8080, &StartSteps::of(true)).await
}

/// The package of the team app, for a test that breaks it.
fn a_copy() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    for file in FILES {
        fs::copy(team_app().join(file), folder.path().join(file)).unwrap();
    }
    folder
}

async fn why_not(folder: &TempDir) -> String {
    match starts(folder.path()).await {
        Err(error @ WiringError::Package { .. }) => error.to_string(),
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("it started"),
    }
}

#[test]
fn both_profiles_can_name_a_package_and_none_means_the_class_app() {
    for profile in [OFFLINE, LIVE] {
        assert!(settings(profile, &[]).unwrap().package.is_empty());
        let read = settings(profile, &[("package", json!("/srv/team-app"))]).unwrap();
        let folder = PathBuf::from("/srv/team-app");
        assert_eq!(read.package, std::slice::from_ref(&folder));
        if let Outside::Real(real) = read.outside {
            assert_eq!(real.package, std::slice::from_ref(&folder));
        }
        // With the next contract, in the order in which they came.
        let two = json!(["/srv/team-app", "/srv/team-app-v2"]);
        let read = settings(profile, &[("package", two)]).unwrap();
        assert_eq!(read.package, [folder, "/srv/team-app-v2".into()]);
        for wrong in [
            json!(""),
            json!(7),
            Value::Null,
            json!([]),
            json!(["/srv/a", ""]),
        ] {
            let error = settings(profile, &[("package", wrong)]).err().unwrap();
            let field = "package".to_owned();
            let problem = Problem::Wrong;
            assert_eq!(error, SettingsError::Field { field, problem });
        }
        // Two answers to what the database begins with.
        let both = [
            ("package", json!("/srv/team-app")),
            ("school", json!("demo")),
        ];
        let error = settings(profile, &both).err().unwrap();
        assert!(error.to_string().contains("school"), "{error}");
    }
}

#[tokio::test]
async fn control_starts_with_a_package_and_its_people_can_sign_in() {
    let parts = starts(&team_app()).await.unwrap();
    let (app, host) = (&parts.sites.app, "app.localhost:8080");
    let page = ask(app, "GET /", host, "", "").await;
    for title in ["Admin", "Admin, member", "Guest", "Member"] {
        assert!(
            page.contains(&format!("<legend>{title}</legend>")),
            "{page}"
        );
    }
    assert!(page.contains(">Ilse Marrow<"), "{page}");
    let school = ["Pupils", "Teachers", "Parents", "school"];
    assert!(school.iter().all(|word| !page.contains(word)), "{page}");

    let browser = between(&page, "", ";");
    let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"");
    let form = format!("{FORM_ID}={form}&person=ilse-marrow");
    let signed_in = ask(app, &format!("POST {SIGN_IN}"), host, browser, &form).await;
    let page = ask(app, "GET /", host, between(&signed_in, "", ";"), "").await;
    assert!(
        page.contains("You are <strong>Ilse Marrow</strong>"),
        "{page}"
    );

    let door = ask(app, "GET /", "localhost:8080", "", "").await;
    assert!(!door.contains("school"), "{door}");
}

/// What `manage` shows to an owner who has signed in, on each of these pages.
async fn an_owner_opens(owner: &str, package: Option<PathBuf>, paths: [&str; 3]) -> Vec<String> {
    let mut more = vec![("owners", json!([owner]))];
    more.extend(package.map(|folder| ("package", json!(folder))));
    let settings = settings(OFFLINE, &more).unwrap();
    let parts = connect(&settings, 8080, &StartSteps::of(true)).await;
    let sites = parts.unwrap().sites;
    let host = "app.localhost:8080";
    let page = ask(&sites.app, "GET /", host, "", "").await;
    let browser = between(&page, "", ";");
    let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"");
    let form = format!("{FORM_ID}={form}&person={owner}");
    let sign_in = format!("POST {SIGN_IN}");
    let signed_in = ask(&sites.app, &sign_in, host, browser, &form).await;
    let session = between(&signed_in, "", ";");
    let mut pages = Vec::new();
    for path in paths {
        let line = format!("GET {path}");
        pages.push(ask(&sites.manage, &line, "manage.localhost:8080", session, "").await);
    }
    pages
}

/// Nobody has thought through what the roles of an app package may send to each other (spec 13, rule 3). So these pages are for the
/// class app only, and no link leads to them.
#[tokio::test]
async fn in_an_app_package_nobody_shares_a_change() {
    let paths = ["/", OTHERS, SHARING];
    let titles = [
        "Changes for others",
        "Changes of others",
        "Changes for others",
    ];
    let missing = "There is no such page";
    let class_app = an_owner_opens("teacher-1", None, paths).await;
    for (page, title) in class_app.iter().zip(titles) {
        assert!(page.contains(title) && !page.contains(missing), "{page}");
    }
    let package = an_owner_opens("ilse-marrow", Some(team_app()), paths).await;
    assert!(!package[0].contains(missing), "{}", package[0]);
    for link in [OTHERS, SHARING] {
        assert!(
            !package[0].contains(&format!("\"{link}\"")),
            "{}",
            package[0]
        );
    }
    for page in &package[1..] {
        assert!(page.contains(missing), "{page}");
    }
}

/// What one page of this person hears at the data address of the program.
async fn asks_for_data(parts: &Parts, who: &str, path: &str) -> u16 {
    let mut visitor = Visitor::new(who);
    // The one of the profile `offline`.
    visitor.release = release("offline-1");
    parts.ledger.save_machine(&visitor.machine()).await.unwrap();
    let mut pass = visitor.pass();
    // Each page is opened once.
    let name = format!("request{}", path.replace(['/', '.'], "-"));
    pass.request = RequestId::new(name).unwrap();
    let page = ActivePage {
        pass,
        world: World::Live,
        may_write: true,
        form: None,
        fixed_time: None,
    };
    let pass = parts.access.open(page).unwrap();
    let request = Request::get(path)
        .header(KEY_HEADER, parts.doorman_key().expose())
        .header(MACHINE_HEADER, "machine-1")
        .header("x-app-pass", pass.expose());
    let endpoint = parts.data_endpoint();
    let answer = endpoint.answer(request.body(Vec::new()).unwrap()).await;
    answer.status().as_u16()
}

/// The first run of the team app on virtax failed because its program had left the contract out here: then these are the
/// addresses of the class app, and every page of the app is refused.
#[tokio::test]
async fn the_data_address_of_a_program_speaks_the_contract_of_its_package() {
    let parts = starts(&team_app()).await.unwrap();
    let who = "ilse-marrow";
    assert_eq!(asks_for_data(&parts, who, "/v1/me.get").await, 200);
    assert_eq!(asks_for_data(&parts, who, "/v1/me").await, 403);

    let class_app = settings(OFFLINE, &[]).unwrap();
    let parts = connect(&class_app, 8080, &StartSteps::default()).await;
    let parts = parts.unwrap();
    assert_eq!(asks_for_data(&parts, "pupil-1", "/v1/me").await, 200);
    assert_eq!(asks_for_data(&parts, "pupil-1", "/v1/me.get").await, 403);
}

#[test]
fn a_person_has_all_their_roles_and_the_names_of_their_groups() {
    let people = AppPackage::read(&team_app()).unwrap().people();
    assert_eq!(people.len(), 60);
    let known = |id: &str| -> &TestPerson {
        let mut people = people.iter();
        people.find(|one| one.id.as_str() == id).unwrap()
    };
    let words = |id: &str| match known(id).role {
        Role::Of(words) => words.as_str(),
        Role::Pupil | Role::Teacher | Role::Parent => panic!("a role of the class app"),
    };
    assert_eq!(words("teodor-quill"), "admin, member");
    let both = "Programme (admin), Site and Stages (member)";
    assert_eq!(known("teodor-quill").about.as_deref(), Some(both));
    assert_eq!(known("nadia-fenwick").about.as_deref(), Some("Programme"));
}

/// Never a start with half an app, or with the class app instead.
#[tokio::test]
async fn a_package_that_lacks_a_file_ends_the_start_with_its_name() {
    for file in FILES {
        let folder = a_copy();
        fs::remove_file(folder.path().join(file)).unwrap();
        let why = why_not(&folder).await;
        assert!(why.contains(file), "{file}: {why}");
    }
}

#[tokio::test]
async fn a_contract_or_data_that_do_not_fit_end_the_start_and_say_where() {
    let folder = a_copy();
    let file = folder.path().join("contract.json");
    let mut contract: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let read = contract["reads"]["tasks.list"].as_object_mut().unwrap();
    read.remove("who").unwrap();
    fs::write(&file, contract.to_string()).unwrap();
    let why = why_not(&folder).await;
    assert!(
        why.contains("contract.json") && why.contains("who"),
        "{why}"
    );

    let folder = a_copy();
    let file = folder.path().join("data.json");
    let mut data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    data["tables"]["tasks"][0]["project"] = json!(9999);
    fs::write(&file, data.to_string()).unwrap();
    let why = why_not(&folder).await;
    assert!(
        why.contains("data.json") && why.contains("project"),
        "{why}"
    );
}

fn team_app_2() -> PathBuf {
    team_app().join("../../team-app-v2/package")
}

/// The people and the data come from the first folder, and the second one has what is new. Until the update the tables
/// have the first contract, so nobody is answered in the second one.
#[tokio::test]
async fn control_starts_with_two_contracts_and_the_second_one_waits_for_the_update() {
    let package = AppPackage::read_all(&[team_app(), team_app_2()]).unwrap();
    let contracts = package.unwrap().contracts;
    let names: Vec<_> = contracts.all().map(|one| one.name()).collect();
    assert_eq!(names, ["team-app-v1", "team-app-v2"]);
    let folders = json!([team_app(), team_app_2()]);
    let settings = settings(OFFLINE, &[("package", folders)]).unwrap();
    let parts = connect(&settings, 8080, &StartSteps::of(true)).await;
    let (parts, who) = (parts.unwrap(), "ilse-marrow");
    assert_eq!(asks_for_data(&parts, who, "/v1/me.get").await, 200);
    assert_eq!(asks_for_data(&parts, who, "/v2/me.get").await, 403);
}

#[test]
fn a_contract_that_does_not_follow_the_one_before_it_ends_the_start_with_its_file() {
    let why = |folders: &[PathBuf]| AppPackage::read_all(folders).unwrap_err().to_string();
    let wrong = why(&[team_app(), team_app()]);
    assert!(
        wrong.contains("contract.json") && wrong.contains("number"),
        "{wrong}"
    );
    // The oldest one has the data.
    let wrong = why(&[team_app_2(), team_app()]);
    assert!(wrong.contains("data.json"), "{wrong}");
}

/// The tables stay as they are when somebody changes the file, and the new rights would count without a word.
#[tokio::test]
async fn a_database_that_was_made_for_another_contract_ends_the_start() {
    let package = Arc::new(AppPackage::read(&team_app()).unwrap());
    let live = Arc::new(FakeLive::default());
    let release = release("release-1");
    live.add_app(
        World::Live,
        package.contracts.clone(),
        &package.data,
        release,
    );
    let hosted = |package| Hosted {
        package,
        store: live.clone(),
    };
    assert_eq!(hosted(package).fits_its_database().await, Ok(()));

    let folder = a_copy();
    let file = folder.path().join("contract.json");
    let guests_may = fs::read_to_string(&file).unwrap().replacen(
        r#""roles": ["admin"]"#,
        r#""roles": ["admin", "guest"]"#,
        1,
    );
    fs::write(&file, guests_may).unwrap();
    // With the next contract beside it, the old one still fits.
    let both = AppPackage::read_all(&[team_app(), team_app_2()]).unwrap();
    let both = Arc::new(both.unwrap());
    assert_eq!(hosted(both).fits_its_database().await, Ok(()));
    let changed = Arc::new(AppPackage::read(folder.path()).unwrap());
    let error = hosted(changed).fits_its_database().await;
    assert_eq!(error, Err(WiringError::OtherContract));
}

/// Without it, everybody would take the live release for one with the first contract.
#[tokio::test]
async fn a_live_release_with_the_next_contract_that_nobody_wrote_down_ends_the_start() {
    let package = AppPackage::read_all(&[team_app(), team_app_2()]).unwrap();
    let package = Arc::new(package.unwrap());
    let live = Arc::new(FakeLive::default());
    let (contracts, first) = (package.contracts.clone(), release("release-1"));
    live.add_app(World::Live, contracts, &package.data, first.clone());
    let hosted = Hosted {
        package: package.clone(),
        store: live.clone(),
    };
    let nothing = FakeReleases::default();
    let knows = || hosted.knows_the_live_release(&*live, &nothing);
    // The image of the first one can come from the settings.
    assert_eq!(knows().await, Ok(()));

    let next = package.contracts.all().last().unwrap().hash();
    let change = Migration {
        id: MigrationId::new("contract-2").unwrap(),
        path: AssetPath::new("contracts/contract.json").unwrap(),
        sha256: next,
    };
    live.close_gate(&World::Live).await.unwrap();
    live.migrate(&World::Live, &[change]).await.unwrap();
    live.open_gate(&World::Live).await.unwrap();
    let gone = WiringError::ReleaseGone { release: first };
    assert_eq!(knows().await, Err(gone));
}
