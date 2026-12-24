//! What our page does beyond the tests in `frame/`: the way back to the page that somebody wanted, and
//! what the listener says in its place.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "frame/browser.rs"]
mod browser;
#[path = "router/stage.rs"]
mod stage;
#[path = "router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

use browser::{APP, MANAGE, Ours, TRY};
use control::frame::{SESSION_COOKIE, SIGN_IN, TRIAL_YES};
use control::shell::site::{NoAnswer, Site};
use stage::{ANA, play};

/// The first click on "yes" comes to `manage` without a session there.
#[test]
fn whoever_asks_for_a_page_on_manage_comes_back_to_that_page() {
    play(async {
        let ours = Ours::new().await;
        for (wanted, shown) in [
            (TRIAL_YES, TRIAL_YES),
            ("/wishes?id=a%20b&page=2", "/wishes?id=a%20b&page=2"),
            // They can't stand in a cookie, or are longer than any page of ours.
            ("/wishes?a;b", "/"),
            (&format!("/{}", "a".repeat(600)), "/"),
        ] {
            let mut ana = ours.browser();
            ana.signs_in(ANA).await;
            let page = ana.open(MANAGE, wanted).await;
            assert_eq!((page.host.as_str(), page.path.as_str()), (MANAGE, shown));
            assert_eq!(ana.person(MANAGE).await.as_deref(), Some(ANA));
        }
    });
}

/// Only this browser has the cookie, but a page of a neighbour address could plant one on some hosts.
#[test]
fn a_planted_path_does_not_lead_away() {
    play(async {
        let ours = Ours::new().await;
        for planted in ["//evil.test/", "https://evil.test/", "/\\evil.test", ""] {
            let mut ana = ours.browser();
            ana.signs_in(ANA).await;
            let code = ana.stops_before(MANAGE).await.pop().unwrap();
            for ask in ana.cookies.get_mut(MANAGE).unwrap().values_mut() {
                *ask = format!("{}{planted}", &ask[..32]);
            }
            let page = ana.open(MANAGE, &code).await;
            assert_eq!((page.host.as_str(), page.path.as_str()), (MANAGE, "/"));
            assert_eq!(ana.person(MANAGE).await.as_deref(), Some(ANA));
        }
    });
}

#[test]
fn a_code_for_one_address_does_not_work_on_the_other() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.tries(ANA, "steps").await;
        for (host, other) in [(TRY, MANAGE), (MANAGE, TRY)] {
            let mut ana = ours.browser();
            ana.signs_in(ANA).await;
            let code = ana.stops_before(host).await.pop().unwrap();
            let asked = ana.cookies[host].clone();
            ana.cookies.insert(other.to_owned(), asked);
            assert_eq!(ana.open(other, &code).await.status, 403);
            assert_eq!(ana.person(other).await, None);
            ana.open(host, &code).await;
            assert_eq!(ana.person(host).await.as_deref(), Some(ANA));
        }
    });
}

/// Somebody else at the same computer must not find the person from before.
#[test]
fn signing_in_as_somebody_else_ends_the_session_from_before() {
    play(async {
        let ours = Ours::new().await;
        let mut visitor = ours.browser();
        let form = visitor.open(APP, "/").await.form_id(SIGN_IN);
        visitor.signs_in(ANA).await;
        let old = visitor.cookies.clone();
        // The sign-in page was still open in another tab.
        let fields = [
            (control::frame::FORM_ID, form.as_str()),
            ("person", "pupil-2"),
        ];
        visitor.send(visitor.post(APP, SIGN_IN, &fields)).await;
        assert_eq!(visitor.person(APP).await.as_deref(), Some("pupil-2"));
        visitor.cookies = old;
        assert_eq!(visitor.person(APP).await, None);
    });
}

#[test]
fn a_request_that_the_listener_did_not_read_gets_a_page_of_ours() {
    play(async {
        let ours = Ours::new().await;
        let (head, ()) = ours.browser().get(APP, SIGN_IN).map(|_| ()).into_parts();
        for (why, status) in [
            (NoAnswer::TooLarge, 413),
            (NoAnswer::TooSlow, 408),
            (NoAnswer::Malformed, 400),
            (NoAnswer::Panicked, 500),
        ] {
            let answer = ours.frame.in_place_of_an_answer(&head, why);
            assert_eq!(answer.status(), status);
            assert_eq!(browser::header(&answer, "connection"), "close");
            let page = String::from_utf8(answer.into_body()).unwrap();
            assert_eq!(browser::all(&page, "a", "href"), ["/"]);
        }
    });
}
