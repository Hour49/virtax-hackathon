//! Regressions for capacity eviction and fair session admission, through Router's public API.

mod support;

use super::*;
use std::sync::atomic::Ordering;
use support::{Fixture, ResponseFuture, play, poll};
use tokio::time::Instant;

#[test]
fn page_257_retires_only_the_oldest_form_and_preserves_its_text() {
    play(async {
        let fixture = Fixture::new().await;
        let key = fixture.login("pupil-1", "one").await;
        let tab = fixture.tab(&key).await;
        let other_key = fixture.login("pupil-1", "another session").await;
        let other = fixture.tab(&other_key).await;
        let untouched = other.form(&fixture).await;
        let first = tab.form(&fixture).await;
        let second = tab.form(&fixture).await;
        for _ in 2..257 {
            tab.form(&fixture).await;
        }
        assert_eq!(fixture.router.answer(tab.save(&second)).await.status(), 200);
        assert_eq!(
            fixture.router.answer(other.save(&untouched)).await.status(),
            200
        );
        let response = fixture.router.answer(tab.save(&first)).await;
        assert_eq!(response.status(), 409);
        assert_eq!(
            fixture.said(),
            OurPage::GivenBack {
                why: GivenBack::FormOver,
                typed: Typed(vec![("text".into(), "my homework".into())]),
            }
        );
        fixture.clean();
    });
}

#[test]
fn reload_33_retires_only_its_persons_oldest_view() {
    play(async {
        let fixture = Fixture::new().await;
        let key = fixture.login("pupil-1", "one").await;
        let other_key = fixture.login("pupil-2", "two").await;
        let other = fixture.tab(&other_key).await;
        // Signing in once more gives nobody more views.
        let again = fixture.login("pupil-1", "another session").await;
        let first = fixture.tab(&key).await;
        let old_form = first.form(&fixture).await;
        let second = fixture.tab(&key).await;
        for reload in 2..33 {
            let key = if reload % 2 == 0 { &key } else { &again };
            fixture.tab(key).await.form(&fixture).await;
        }
        assert_eq!(fixture.router.answer(second.page("/")).await.status(), 200);
        assert_eq!(fixture.router.answer(other.page("/")).await.status(), 200);
        assert_eq!(fixture.router.answer(first.page("/")).await.status(), 409);
        assert_eq!(fixture.said(), OurPage::Moved);
        assert_eq!(
            fixture.router.answer(first.save(&old_form)).await.status(),
            409
        );
        assert_eq!(
            fixture.said(),
            OurPage::GivenBack {
                why: GivenBack::AppUpdated,
                typed: Typed(vec![("text".into(), "my homework".into())]),
            }
        );
        fixture.clean();
    });
}

/// One person who reloads all day fills only their own part of the store.
#[test]
fn thousands_of_reloads_lock_nobody_out() {
    play(async {
        let fixture = Fixture::new().await;
        let key = fixture.login("pupil-1", "one").await;
        let other_key = fixture.login("pupil-2", "two").await;
        let other = fixture.tab(&other_key).await;
        for _ in 0..4200 {
            fixture.router.view(&key, Show::Current).await.unwrap();
        }
        let last = fixture.tab(&key).await;
        assert_eq!(fixture.router.answer(last.page("/")).await.status(), 200);
        assert_eq!(fixture.router.answer(other.page("/")).await.status(), 200);
        fixture.tab(&other_key).await;
    });
}

#[test]
fn one_sessions_running_requests_leave_room_for_other_sessions() {
    play(session_limit(false));
}

#[test]
fn one_sessions_waiting_requests_leave_room_for_other_sessions() {
    play(session_limit(true));
}

async fn session_limit(closed: bool) {
    let fixture = Fixture::new().await;
    let key = fixture.login("pupil-1", "one").await;
    let other_key = fixture.login("pupil-2", "two").await;
    let first = fixture.tab(&key).await;
    let second = fixture.tab(&key).await;
    let other = fixture.tab(&other_key).await;
    let form = first.form(&fixture).await;
    if closed {
        fixture.router.close().await;
    }
    let mut hanging: Vec<ResponseFuture<'_>> = Vec::new();
    for index in 0..16 {
        let tab = if index % 2 == 0 { &first } else { &second };
        let mut request: ResponseFuture<'_> = Box::pin(fixture.router.answer(tab.page("/hold")));
        assert!(poll(request.as_mut()).is_pending());
        hanging.push(request);
    }
    let before = Instant::now();
    let response = fixture.router.answer(first.save(&form)).await;
    assert_eq!(response.status(), 503);
    assert_eq!(
        fixture.said(),
        OurPage::Updating {
            typed: Some(Typed(vec![("text".into(), "my homework".into())])),
        }
    );
    assert!(before.elapsed().is_zero());
    let mut neighbours_page = Box::pin(fixture.router.answer(other.page("/")));
    if closed {
        assert!(poll(neighbours_page.as_mut()).is_pending());
        fixture.router.open();
    }
    assert_eq!(neighbours_page.await.status(), 200);
    assert!(before.elapsed().is_zero());
    // Drop one waiting/running request. Its session place must immediately be reusable.
    drop(hanging.pop());
    let mut replacement = Box::pin(fixture.router.answer(second.page("/hold")));
    assert!(poll(replacement.as_mut()).is_pending());
    drop(replacement);
    drop(hanging);
    assert_eq!(fixture.router.answer(first.page("/")).await.status(), 200);
    assert!(before.elapsed().is_zero());
    fixture.clean();
}

#[test]
fn a_dropped_request_releases_its_session_place() {
    play(async {
        let fixture = Fixture::new().await;
        let key = fixture.login("pupil-1", "one").await;
        let tab = fixture.tab(&key).await;
        let mut hanging: Vec<ResponseFuture<'_>> = (0..16)
            .map(|_| Box::pin(fixture.router.answer(tab.page("/hold"))) as ResponseFuture<'_>)
            .collect();
        for request in &mut hanging {
            assert!(poll(request.as_mut()).is_pending());
        }
        let before = Instant::now();
        assert_eq!(fixture.router.answer(tab.page("/")).await.status(), 503);
        drop(hanging.pop());
        assert_eq!(fixture.router.answer(tab.page("/")).await.status(), 200);
        assert!(before.elapsed().is_zero());
        drop(hanging);
        assert_eq!(fixture.guest.closed.load(Ordering::SeqCst), 17);
        fixture.clean();
    });
}

#[test]
fn the_router_answers_at_most_256_requests_at_once() {
    play(async {
        let fixture = Fixture::new().await;
        let mut tabs = Vec::new();
        for index in 0..17 {
            let key = fixture.login("pupil-1", &format!("session-{index}")).await;
            tabs.push(fixture.tab(&key).await);
        }
        let mut hanging: Vec<ResponseFuture<'_>> = Vec::new();
        for index in 0..256 {
            let request = tabs[index / 16].page("/hold");
            let mut answer: ResponseFuture<'_> = Box::pin(fixture.router.answer(request));
            assert!(poll(answer.as_mut()).is_pending());
            hanging.push(answer);
        }
        let last = &tabs[16];
        assert_eq!(fixture.router.answer(last.page("/")).await.status(), 503);
        drop(hanging.pop());
        assert_eq!(fixture.router.answer(last.page("/")).await.status(), 200);
        drop(hanging);
        fixture.clean();
    });
}

#[test]
fn the_global_gate_still_has_two_hundred_places_across_sessions() {
    play(async {
        let fixture = Fixture::new().await;
        let mut tabs = Vec::new();
        for index in 0..14 {
            let key = fixture.login("pupil-1", &format!("session-{index}")).await;
            tabs.push(fixture.tab(&key).await);
        }
        fixture.router.close().await;
        let mut waiting: Vec<ResponseFuture<'_>> = Vec::new();
        for index in 0..200 {
            let request = tabs[index / 16].page("/");
            let mut answer: ResponseFuture<'_> = Box::pin(fixture.router.answer(request));
            assert!(poll(answer.as_mut()).is_pending());
            waiting.push(answer);
        }
        let before = Instant::now();
        assert_eq!(
            fixture.router.answer(tabs[13].page("/")).await.status(),
            503
        );
        assert!(before.elapsed().is_zero());
        drop(waiting.pop());
        let mut replacement = Box::pin(fixture.router.answer(tabs[13].page("/")));
        assert!(poll(replacement.as_mut()).is_pending());
        fixture.router.open();
        assert_eq!(replacement.await.status(), 200);
        for answer in waiting {
            assert_eq!(answer.await.status(), 200);
        }
        assert!(before.elapsed().is_zero());
        fixture.clean();
    });
}

#[test]
fn a_configured_session_limit_recovers_after_success_failure_and_timeouts() {
    play(async {
        let mut settings = Settings::new("https", "yours.test");
        assert_eq!(settings.session_requests, 16);
        settings.session_requests = 1;
        let fixture = Fixture::with_settings(settings).await;
        let key = fixture.login("pupil-1", "one").await;
        let tab = fixture.tab(&key).await;
        for (path, status) in [("/", 200), ("/failed", 502), ("/hold", 502)] {
            assert_eq!(fixture.router.answer(tab.page(path)).await.status(), status);
            assert_eq!(fixture.router.answer(tab.page("/")).await.status(), 200);
        }
        fixture.router.close().await;
        assert_eq!(fixture.router.answer(tab.page("/")).await.status(), 503);
        fixture.router.open();
        assert_eq!(fixture.router.answer(tab.page("/")).await.status(), 200);
        fixture.clean();
    });
}
