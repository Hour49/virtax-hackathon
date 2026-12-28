//! Which school the `offline` profile begins with, as an app in its machine gets it.

use control::frame::{FORM_ID, SIGN_IN, StartSteps};
use control::shell::settings::Settings;
use control::shell::site::Site;
use control::wiring::{Parts, connect};
use http::Request;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use yours_access::{ActivePage, Error, Operation, Output};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::Read;
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::ids::{ActionId, Hash, MachineId, RequestId};
use yours_core::serves::{AppVersion, World};
use yours_core::time::Time;
use yours_testkit::build::{epoch, person, release};

const OFFLINE: &str = include_str!("../../profiles/offline.json");
const ANA: &str = "pupil-1";
/// The time of the offline profile, which stands still.
const NOW: u64 = 1_798_027_200;

async fn offline(school: Option<&str>) -> Parts {
    let mut profile: Map<String, Value> = serde_json::from_str(OFFLINE).unwrap();
    if let Some(school) = school {
        profile.insert("school".to_owned(), json!(school));
    }
    let settings = Settings::read(&Value::Object(profile).to_string(), &|_| None).unwrap();
    let parts = connect(&settings, 8080, &StartSteps::default()).await;
    parts.unwrap()
}

pub fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let rest = text.split_once(before).unwrap_or_else(|| panic!("{text}"));
    rest.1
        .split_once(after)
        .unwrap_or_else(|| panic!("{text}"))
        .0
}

/// The page and the first cookie of an answer.
pub async fn ask(site: &Arc<dyn Site>, line: &str, host: &str, cookie: &str, form: &str) -> String {
    let (method, path) = line.split_once(' ').unwrap();
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .header("origin", format!("http://{host}"))
        .header("cookie", cookie)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form.as_bytes().to_vec())
        .unwrap();
    let answer = site.answer(request).await;
    let cookie = answer.headers().get("set-cookie");
    let cookie = cookie.map_or("", |cookie| cookie.to_str().unwrap());
    let cookie = cookie.to_owned();
    format!("{cookie};{}", String::from_utf8_lossy(answer.body()))
}

/// Ana signs in and opens the app, so a machine of it runs.
async fn ana_opens_the_app(parts: &Parts) {
    let (app, host) = (&parts.sites.app, "app.localhost:8080");
    let page = ask(app, "GET /", host, "", "").await;
    let browser = between(&page, "", ";");
    let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"");
    let form = format!("{FORM_ID}={form}&person={ANA}");
    let signed_in = ask(app, &format!("POST {SIGN_IN}"), host, browser, &form).await;
    let session = between(&signed_in, "", ";");
    let page = ask(app, "GET /", host, session, "").await;
    let frame = between(&page, "src=\"http://", "\"");
    let (host, path) = frame.split_once('/').unwrap();
    let views = &parts.sites.views;
    let entered = ask(views, &format!("GET /{path}"), host, "", "").await;
    let page = ask(views, "GET /", host, between(&entered, "", ";"), "").await;
    assert!(page.contains("The offline app"), "{page}");
}

/// The answer to `GET /v1/assignments` for Ana, whichever machine it is that runs.
async fn anas_assignments(parts: &Parts) -> Value {
    let now = Time::from_seconds(NOW).unwrap();
    for number in 1..20 {
        let machine = MachineId::new(format!("machine-{number:04}")).unwrap();
        let request = RequestId::new(format!("request-{number}")).unwrap();
        let about = PassFor {
            person: person(ANA),
            app_version: AppVersion::Main,
            epoch: epoch(1),
            release: release("offline-1"),
            machine: machine.clone(),
            action: ActionId(Hash::of(b"a page")),
            request,
        };
        let page = ActivePage {
            pass: Pass::new(about, now),
            world: World::Live,
            may_write: false,
            form: None,
            fixed_time: None,
        };
        let pass = parts.access.open(page).unwrap();
        let read = Operation::Read(Read::Assignments { class: None });
        match parts.access.execute(&machine, Some(&pass), &read).await {
            Ok(Output::Read(assignments)) => return assignments,
            Err(Error::Refused(Refusal::MachineUnknown | Refusal::MachineNotRunning)) => {}
            other => panic!("{machine}: {other:?}"),
        }
    }
    panic!("no machine of the app runs")
}

#[tokio::test]
async fn offline_begins_with_the_school_of_the_profile() {
    let first = include_str!("../../../../contracts/seed.json");
    let demo = include_str!("../../../../contracts/demo-school.json");
    for (school, file) in [(None, first), (Some("test"), first), (Some("demo"), demo)] {
        let parts = offline(school).await;
        ana_opens_the_app(&parts).await;
        let found = anas_assignments(&parts).await;
        let of_five = |assignments: &Value| {
            let mut all = assignments.as_array().unwrap().iter();
            all.find(|one| one["id"] == 5).unwrap().clone()
        };
        let file: Value = serde_json::from_str(file).unwrap();
        assert_eq!(
            of_five(&found["items"]),
            of_five(&file["assignments"]),
            "{school:?}"
        );
    }
}
