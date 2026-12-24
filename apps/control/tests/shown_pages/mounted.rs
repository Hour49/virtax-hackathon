//! The kept pages in the whole program, as `mount` puts it together. Whoever forgets them there, or asks the
//! router first, has a page for the owner with frames that show only a refusal.

use crate::stage::{NEW, OLD, body, kept, value, which};
use control::manage::updates::shown::Side;
use control::router;
use control::shell::site::{Public, Site};
use control::wiring::{Mounted, Ports, mount};
use http::{Request, Response};
use std::sync::Arc;
use yours_core::operation::{NoHook, Runner};
use yours_testkit::build::{release, school_time};
use yours_testkit::fleet::FakeFleet;
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};

const HOST: &str = "localhost:8080";

async fn program() -> Mounted {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let ledger = Arc::new(FakeLedger::default());
    let clock = Arc::new(FakeClock::new(school_time()));
    let platform = Arc::new(FakePlatform::default());
    let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone());
    let ports = Ports {
        live: live.clone(),
        release: live,
        runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
        ledger,
        fleet: Arc::new(fleet),
        workspace: platform.clone(),
        dialer: platform,
        kept: Arc::new(FakeKeptPages::default()),
        clock,
        ids: Arc::new(FakeIds::default()),
        ai: None,
    };
    let settings = router::Settings::new("http", HOST);
    let mounted = mount(ports, settings, [3; 32]).await.unwrap();
    // As the run of an update does it. If the frames had others, they would show nothing.
    mounted.kept.keep(&kept(1)).await.unwrap();
    mounted
}

/// As the listener asks: an early answer ends the request.
async fn asks(public: &Public, host: &str, path: &str, cookie: &str) -> Response<Vec<u8>> {
    let request = Request::get(path).header("host", host);
    let request = request.header("sec-fetch-dest", "iframe");
    let request = request.header("cookie", cookie).body(vec![]).unwrap();
    let (head, body) = request.into_parts();
    match public.before_the_body(&head) {
        Some(answer) => answer,
        None => public.answer(Request::from_parts(head, body)).await,
    }
}

#[tokio::test]
async fn the_kept_pages_stand_before_the_router_in_the_whole_program() {
    let program = program().await;
    let shown = program.shown;
    let public = Public::new("localhost", program.sites);
    for (side, html) in [(Side::Old, OLD), (Side::New, NEW)] {
        let address = shown.address(which(side));
        let host = address.origin.strip_prefix("http://").unwrap();
        assert!(host.ends_with(&format!(".{HOST}")), "{host}");
        let answer = asks(&public, host, address.enter.expose(), "").await;
        assert_eq!(answer.status(), 303, "{side:?}: {}", body(&answer));
        let cookie = value(&answer, "set-cookie");
        let cookie = cookie.split(';').next().unwrap();
        let page = asks(&public, host, &value(&answer, "location"), cookie).await;
        assert_eq!((page.status().as_u16(), body(&page).as_str()), (200, html));
    }
    // An address that nobody gave out is still the router's, and it refuses.
    let stranger = asks(&public, &format!("0123.{HOST}"), "/", "").await;
    assert!(!stranger.status().is_success(), "{}", stranger.status());
    assert!(!body(&stranger).is_empty(), "nobody has answered");
}
