//! `mount_with` hands the sentence to the pages, and `mount` hands over none.

use control::frame::SESSION_COOKIE;
use control::router;
use control::wiring::{Mounted, Ports, mount, mount_with};
use http::Request;
use std::sync::Arc;
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::live::{LiveStore, Session};
use yours_core::secret::Secret;
use yours_testkit::build::{person, release, school_time};
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::FakeFleet;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

const SENTENCE: &str = "Demo without virtax: containers stand in for its machines.";
/// Somebody is signed in with it.
const KEY: &str = "session-of-pupil-1";

async fn ports() -> Ports {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let session = Session {
        key: Secret::new(KEY.to_owned()),
        person: person("pupil-1"),
        until: school_time().plus(3600),
    };
    live.add_session(&session).await.unwrap();
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let platform = Arc::new(FakePlatform::default());
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    Ports {
        connections: Arc::new(FakeConnections::new(platform.clone(), live.clone())),
        live: live.clone(),
        release: live,
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
        ledger,
        fleet: Arc::new(fleet),
        workspace: platform.clone(),
        dialer: platform,
        kept: Arc::new(yours_testkit::kept_pages::FakeKeptPages::default()),
        releases: Arc::new(yours_testkit::updates::FakeReleases::default()),
        clock,
        ids: Arc::new(FakeIds::default()),
        ai: None,
    }
}

/// On which address, what, if somebody is signed in, and the page of ours that comes. On `manage`, a stranger gets
/// a page only after a form.
const PAGES: [(&str, &str, bool, u16, &str); 6] = [
    ("app", "/", false, 200, "Who do you want to be?"),
    ("app", "/", true, 200, "<iframe"),
    ("try", "/", true, 404, "You are not trying a new version"),
    ("manage", "/", true, 200, "make a wish right now"),
    ("manage", "/nowhere", true, 404, "There is no such page"),
    ("manage", "/wish", false, 409, "You are not signed in"),
];

async fn pages(mounted: &Mounted) -> Vec<String> {
    let mut pages = vec![];
    for (label, path, is_signed_in, status, says) in PAGES {
        let site = match label {
            "app" => &mounted.sites.app,
            "try" => &mounted.sites.trial,
            _ => &mounted.sites.manage,
        };
        let host = format!("{label}.localhost:8080");
        let mut request = Request::builder().uri(path).header("host", &host);
        if is_signed_in {
            request = request.header("cookie", format!("{SESSION_COOKIE}={KEY}"));
        }
        if path == "/wish" {
            let origin = format!("http://{host}");
            request = request.method("POST").header("origin", origin);
            request = request.header("content-type", "application/x-www-form-urlencoded");
        }
        let answer = site.answer(request.body(vec![]).unwrap()).await;
        assert_eq!(answer.status(), status, "{label}{path}");
        let page = String::from_utf8(answer.into_body()).unwrap();
        assert!(page.contains(says), "{label}{path}: {page}");
        pages.push(page);
    }
    pages
}

#[tokio::test]
async fn whoever_mounts_it_may_hand_over_a_sentence() {
    let router = || router::Settings::new("http", "localhost:8080");
    let sentence = Some(SENTENCE.to_owned());
    let with = mount_with(ports().await, router(), vec![], [3; 32], sentence).await;
    for page in pages(&with.unwrap()).await {
        assert_eq!(page.matches(SENTENCE).count(), 1, "{page}");
    }
    let without = mount(ports().await, router(), vec![], [3; 32]).await;
    for page in pages(&without.unwrap()).await {
        assert!(!page.contains("class=\"sentence\""), "{page}");
    }
}
