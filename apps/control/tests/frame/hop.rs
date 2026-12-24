//! How a session gets from `app` to `try` and `manage`, which are other sites for a browser.

use crate::browser::{APP, Browser, MANAGE, Ours, TRY};
use crate::stage::{ANA, play};
use control::frame::Settings;
use std::sync::Arc;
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

/// Codes that wait are in memory, so there is an end to them.
#[test]
fn a_person_with_too_many_codes_loses_their_own_oldest_one() {
    play(async {
        let ours = Ours::new().await;
        let most = Settings::new("https", "yours.test", vec![]).person_codes;
        let mut waiting = vec![waits(&ours, "pupil-2").await];
        for _ in 0..=most {
            waiting.push(waits(&ours, ANA).await);
        }
        // Ben's is older than all of hers.
        assert_eq!(
            work(waiting).await,
            [&[true, false][..], &vec![true; most]].concat()
        );
    });
}

#[test]
fn too_many_codes_of_everybody_end_the_oldest_of_all() {
    play(async {
        let ours = Ours::with(|settings| {
            settings.person_codes = 2;
            settings.all_codes = 3;
        })
        .await;
        let mut waiting = vec![];
        for id in ["pupil-2", ANA, "parent-1", ANA] {
            waiting.push(waits(&ours, id).await);
        }
        assert_eq!(work(waiting).await, [false, true, true, true]);
    });
}

/// A browser of its own that has a code for `manage` and has not used it.
async fn waits(ours: &Arc<Ours>, id: &str) -> (Browser, String) {
    let mut browser = ours.browser();
    browser.signs_in(id).await;
    let code = browser.stops_before(MANAGE).await.pop().unwrap();
    // Otherwise it would just get another one.
    browser.cookies.remove(APP);
    (browser, code)
}

async fn work(waiting: Vec<(Browser, String)>) -> Vec<bool> {
    let mut all = vec![];
    for (mut browser, code) in waiting {
        browser.open(MANAGE, &code).await;
        all.push(browser.person(MANAGE).await.is_some());
    }
    all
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
