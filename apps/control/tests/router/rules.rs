//! Rules that stood in the router without a test that would notice if they went (#80, point 8).

use crate::stage::{ANA, BEN, Plan, Stage, Tab, enter, html, play, settle};
use crate::watch::Sessions;
use control::router::{OurPage, Show};
use http::{HeaderValue, Method};
use std::time::Duration;
use tokio::time::Instant;
use yours_core::ports::router::PageGate;

const FAILED: OurPage = OurPage::Failed {
    offers_normal_app: false,
    typed: None,
};

/// At each of the three places where the router asks whose session it is.
#[test]
fn a_session_that_belongs_to_somebody_else_now_is_refused() {
    play(async {
        let stage = Stage::new().await;
        let key = stage.signs_in(ANA, "one").await;
        let open = async || stage.router.view(&key, Show::Current).await.unwrap();
        let tab = stage.enter(open().await).await;
        let at_the_entrance = open().await;
        stage.router.close().await;
        let held = tab.clone();
        let held = tokio::spawn(async move { held.get("/").await });
        settle().await;

        stage.gives_the_key_to(&key, BEN).await;
        let begin = Instant::now();
        // Even with a closed gate, this one does not wait.
        assert_eq!(stage.ours(&tab.get("/").await), OurPage::Refused);
        assert!(begin.elapsed().is_zero());
        let entered = stage.ask(enter(&at_the_entrance)).await;
        assert_eq!(stage.ours(&entered), OurPage::Refused);
        stage.router.open();
        assert_eq!(stage.ours(&held.await.unwrap()), OurPage::Refused);
        assert!(stage.watch.leases().is_empty());
    });
}

/// Its session and version are the same. Only the view is over.
#[test]
fn a_view_that_was_pushed_out_at_the_gate_has_moved() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.router.close().await;
        let asks = tab.clone();
        let held = tokio::spawn(async move { asks.get("/").await });
        settle().await;
        for _ in 0..32 {
            stage.view(ANA, Show::Current).await.unwrap();
        }
        stage.router.open();
        assert_eq!(stage.ours(&held.await.unwrap()), OurPage::Moved);
        assert!(stage.watch.leases().is_empty());
    });
}

#[test]
fn a_new_version_ends_a_view_before_it_was_entered() {
    play(async {
        let stage = Stage::new().await;
        let view = stage.view(ANA, Show::Current).await.unwrap();
        stage.moves_to(ANA, "steps").await;
        let answer = stage.ask(enter(&view)).await;
        assert_eq!(stage.ours(&answer), OurPage::Moved);
    });
}

/// The store looks at the time too. If it ever forgets, the router doesn't.
#[test]
fn a_session_ends_also_if_the_store_forgets_the_time() {
    play(async {
        let stage = Stage::new().await;
        stage.watch.sessions_are(Sessions::AlsoOver);
        let tab = stage.opens(ANA, Show::Current).await;
        let week = 7 * 24 * 3600;
        stage.clock.pass(week - 1);
        tab.shows("/").await;
        stage.clock.pass(1);
        let over = OurPage::SignedOut { typed: None };
        assert_eq!(stage.ours(&tab.get("/").await), over);
    });
}

#[test]
fn a_database_that_says_nothing_has_ten_seconds() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        // The first look is for the session, the second one for the version.
        for is_session in [true, false] {
            if is_session {
                stage.watch.sessions_are(Sessions::Silent);
            } else {
                stage.watch.sessions_are(Sessions::Right);
                stage.turns.hold(true);
            }
            let begin = Instant::now();
            assert_eq!(stage.ours(&tab.get("/").await), FAILED);
            assert_eq!(begin.elapsed().as_secs(), 10);
        }
        assert!(stage.watch.leases().is_empty());
    });
}

/// A pass lives for a minute, whatever the settings say.
#[test]
fn an_app_never_has_more_time_than_its_pass() {
    play(async {
        let mut stage = Stage::new().await;
        stage
            .restart_with(|settings, _| settings.answer_time = Duration::from_secs(300))
            .await;
        let tab = stage.opens(ANA, Show::Current).await;
        stage.watch.plan("/never", Plan::Never);
        let begin = Instant::now();
        assert_eq!(stage.ours(&tab.get("/never").await), FAILED);
        assert_eq!(begin.elapsed().as_secs(), 59);
        assert_eq!(stage.last_sent().limits.time, Duration::from_secs(59));
        stage.watch.assert_clean();
    });
}

#[test]
fn a_request_with_too_many_or_too_long_headers_reaches_nobody() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        // `Tab::page` has three.
        let with = |tab: &Tab, count: usize, value: &str| {
            let mut request = tab.page("/");
            for _ in 0..count {
                let value = HeaderValue::from_str(value).unwrap();
                request.headers_mut().append("x-more", value);
            }
            request
        };
        assert_eq!(stage.ask(with(&tab, 61, "")).await.status(), 200);
        let sent = stage.watch.sent().len();
        for request in [with(&tab, 62, ""), with(&tab, 1, &"a".repeat(32 * 1024))] {
            let answer = stage.ask(request).await;
            assert_eq!(stage.ours(&answer), OurPage::TooLarge);
        }
        assert_eq!(stage.watch.sent().len(), sent);
    });
}

#[test]
fn an_answer_with_too_long_headers_or_an_odd_status_is_not_shown() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let long = |length: usize| {
            let mut page = html(200, "fine");
            page.headers.push(("x-more".to_owned(), "a".repeat(length)));
            page
        };
        let odd = |status: u16| html(status, "odd");
        for (page, is_shown) in [
            (long(32 * 1024 - 100), true),
            (long(32 * 1024), false),
            (odd(100), false),
            (odd(101), false),
            (odd(199), false),
        ] {
            stage.watch.plan("/odd", Plan::Page(page));
            let answer = tab.get("/odd").await;
            assert_eq!(answer.status() == 200, is_shown);
            if !is_shown {
                assert_eq!(stage.ours(&answer), FAILED);
            }
        }
        stage.watch.assert_clean();
    });
}

#[test]
fn a_code_is_taken_only_from_the_page_that_opens_the_frame() {
    play(async {
        let stage = Stage::new().await;
        let view = stage.view(ANA, Show::Current).await.unwrap();
        for method in [Method::POST, Method::HEAD, Method::PUT] {
            let mut request = enter(&view);
            *request.method_mut() = method.clone();
            // Everything else is as in a real save, so only the method is wrong.
            let origin = format!("https://{}", view.address).parse().unwrap();
            let kind = HeaderValue::from_static("application/x-www-form-urlencoded");
            request.headers_mut().insert("origin", origin);
            request.headers_mut().insert("content-type", kind);
            let answer = stage.ask(request).await;
            assert_ne!(answer.status(), 303, "{method}");
        }
        stage.enter(view).await.shows("/").await;
    });
}
