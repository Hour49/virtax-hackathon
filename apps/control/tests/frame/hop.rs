//! How a session gets from `app` to `try` and `manage`, which are other sites for a browser.

use crate::browser::{APP, MANAGE, Ours, TRY};
use crate::stage::{ANA, play};
use yours_testkit::live::{LiveCall, LiveFault};

#[test]
fn a_signed_in_person_is_known_on_try_and_manage() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.tries(ANA, "steps").await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        for host in [TRY, MANAGE] {
            let page = ana.open(host, "/").await;
            // The code is not in the address that stays.
            assert_eq!(
                (page.status, page.host.as_str(), page.path.as_str()),
                (200, host, "/")
            );
            assert_eq!(ana.person(host).await.as_deref(), Some(ANA), "{host}");
            // The second time, the cookie is there.
            let steps = ana.trail.len();
            ana.open(host, "/").await;
            assert_eq!(ana.trail.len(), steps, "{host}");
        }
    });
}

#[test]
fn a_stranger_ends_at_the_sign_in() {
    play(async {
        let ours = Ours::new().await;
        for host in [TRY, MANAGE] {
            let mut stranger = ours.browser();
            let page = stranger.open(host, "/").await;
            assert_eq!((page.status, page.host.as_str()), (200, APP), "{host}");
            page.form_id(control::frame::SIGN_IN);
        }
    });
}

/// Otherwise a link could sign a visitor in as somebody else, or a code from a log would be a key.
#[test]
fn a_code_works_once_and_only_in_the_browser_that_asked() {
    play(async {
        let ours = Ours::new().await;
        ours.stage.tries(ANA, "steps").await;
        for host in [TRY, MANAGE] {
            let mut ana = ours.browser();
            ana.signs_in(ANA).await;
            let code = ana.stops_before(host).await.pop().unwrap();
            ana.cookies.remove(APP);
            let before = ana.cookies.clone();
            ana.open(host, &code).await;
            assert_eq!(ana.person(host).await.as_deref(), Some(ANA), "{host}");
            // Again, by the same browser, without the cookie that it got.
            ana.cookies = before;
            assert!(!ana.open(host, &code).await.has_frame());
            assert_eq!(ana.person(host).await, None, "{host}");
            // A new code, but another browser is faster.
            let mut ana = ours.browser();
            ana.signs_in(ANA).await;
            let code = ana.stops_before(host).await.pop().unwrap();
            let mut other = ours.browser();
            other.open(host, "/").await;
            assert!(!other.open(host, &code).await.has_frame());
            assert_eq!(other.person(host).await, None, "{host}");
        }
    });
}

#[test]
fn a_code_works_for_a_minute() {
    play(async {
        let ours = Ours::new().await;
        for (seconds, works) in [(59, true), (60, false)] {
            let mut ana = ours.browser();
            ana.signs_in(ANA).await;
            let code = ana.stops_before(MANAGE).await.pop().unwrap();
            ours.stage.clock.pass(seconds);
            ana.cookies.remove(APP);
            ana.open(MANAGE, &code).await;
            assert_eq!(ana.person(MANAGE).await.is_some(), works, "{seconds}");
        }
    });
}

/// `Browser::send` stops at every redirect that leaves our three addresses.
#[test]
fn the_way_back_is_one_of_our_addresses() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        ana.open(MANAGE, "/").await;
        let asks: Vec<_> = ana
            .trail
            .iter()
            .filter(|one| one.starts_with(APP))
            .cloned()
            .collect();
        assert!(asks.iter().any(|one| one.contains("manage")), "{asks:?}");
        for ask in asks {
            let path = ask.strip_prefix(APP).unwrap();
            for evil in [
                "evil.test",
                "evil.test/",
                "app.evil",
                "0123",
                "//evil.test",
                "",
            ] {
                let page = ana.open(APP, &path.replace("manage", evil)).await;
                assert!([APP, TRY, MANAGE].contains(&page.host.as_str()), "{evil}");
            }
        }
    });
}

/// A store that fails is an error here too, and not "nobody".
#[test]
fn a_store_that_fails_is_not_a_stranger() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        ana.open(MANAGE, "/").await;
        let faults = &ours.stage.live.faults;
        faults.next(LiveCall::Session, LiveFault::Fails);
        assert_eq!(ana.open(MANAGE, "/").await.status, 502);
        assert_eq!(ana.open(MANAGE, "/").await.status, 200);
    });
}
