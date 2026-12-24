//! `mount_with` hands the sentence to the pages, and `mount` hands over none.

use control::frame::SESSION_COOKIE;
use control::router;
use control::shell::site::Site;
use control::wiring::{Mounted, Ports, mount, mount_with};
use http::Request;
use std::sync::Arc;
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::live::{LiveStore, Session};
use yours_core::secret::Secret;
use yours_testkit::build::{person, release, school_time};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

const SENTENCE: &str = "Demo without virtax: containers stand in for its machines.";
const SESSION: &str = "session-of-ana";

async fn ports() -> Ports {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let session = Session {
        key: Secret::new(SESSION.to_owned()),
        person: person("pupil-1"),
        until: school_time().plus(3600),
    };
    live.add_session(&session).await.unwrap();
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let platform = Arc::new(FakePlatform::default());
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    Ports {
        live: live.clone(),
        release: live,
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
        ledger,
        fleet: Arc::new(fleet),
        workspace: platform.clone(),
        dialer: platform,
        kept: Arc::new(yours_testkit::kept_pages::FakeKeptPages::default()),
        clock,
        ids: Arc::new(FakeIds::default()),
        ai: None,
    }
}

/// What a stranger gets on `app`, and somebody who is signed in on `manage`.
async fn first_pages(mounted: &Mounted) -> [String; 2] {
    let ask = async |site: &Arc<dyn Site>, host: &str, cookie: &str| {
        let request = Request::get("/").header("host", host);
        let request = request.header("cookie", cookie).body(vec![]);
        let answer = site.answer(request.unwrap()).await;
        assert_eq!(answer.status(), 200, "{host}");
        String::from_utf8(answer.into_body()).unwrap()
    };
    let signed_in = format!("{SESSION_COOKIE}={SESSION}");
    let sites = &mounted.sites;
    [
        ask(&sites.app, "app.localhost:8080", "").await,
        ask(&sites.manage, "manage.localhost:8080", &signed_in).await,
    ]
}

#[tokio::test]
async fn whoever_mounts_it_may_hand_over_a_sentence() {
    let router = || router::Settings::new("http", "localhost:8080");
    let with = mount_with(ports().await, router(), [3; 32], Some(SENTENCE.to_owned()))
        .await
        .unwrap();
    for page in first_pages(&with).await {
        assert_eq!(page.matches(SENTENCE).count(), 1, "{page}");
    }
    let without = mount(ports().await, router(), [3; 32]).await.unwrap();
    for page in first_pages(&without).await {
        assert!(!page.contains("class=\"sentence\""), "{page}");
    }
}
