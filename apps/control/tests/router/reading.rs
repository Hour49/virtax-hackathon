//! What a second reader found in the router (#80), each with the attack or the person it is about.

use crate::stage::{ANA, BEN, Plan, Stage, enter, hello, play, settle, text};
use control::frame::Pages;
use control::router::{GivenBack, OurPage, Show};
use http::{HeaderValue, Request};
use std::sync::Arc;
use yours_core::ports::guest::DialError;
use yours_testkit::live::{LiveCall, LiveFault};

const MEGABYTE: usize = 1 << 20;

/// A form that is sent to an address that nobody has, from a page there.
fn from_a_stranger(body: String) -> Request<Vec<u8>> {
    let request = Request::post("/x").header("host", "0123.yours.test");
    let request = request.header("origin", "https://0123.yours.test");
    let request = request.header("content-type", "application/x-www-form-urlencoded");
    request.body(body.into_bytes()).unwrap()
}

/// A megabyte of `a&a&a` is half a million fields and took 64 MB. Forty of them ended the process, and
/// nobody had to sign in.
#[test]
fn a_form_has_at_most_a_thousand_fields() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let with = |more: usize| format!("_form_id={form}{}", "&a".repeat(more));
        assert_eq!(tab.post("/", &with(999)).await.status(), 200);
        let sent = stage.watch.sent().len();
        for more in [1000, MEGABYTE / 2 - 100] {
            let answer = tab.post("/", &with(more)).await;
            assert_eq!(stage.ours(&answer), OurPage::TooLarge);
        }
        let known = stage.ask(from_a_stranger(vec!["a"; 1000].join("&"))).await;
        let OurPage::GivenBack { typed, .. } = stage.ours(&known) else {
            panic!("{}", text(&known));
        };
        assert_eq!(typed.0.len(), 1000);
        let many = stage.ask(from_a_stranger("a&".repeat(MEGABYTE / 2))).await;
        assert_eq!(stage.ours(&many), OurPage::TooLarge);
        assert_eq!(stage.watch.sent().len(), sent);
        stage.watch.assert_clean();
    });
}

/// `"` becomes `&quot;`, so a megabyte would become six, and somebody who doesn't take the answer keeps
/// it for a minute. A browser sends `%22`, so the longest text that a person can send still comes back.
#[test]
fn our_page_is_at_most_a_little_longer_than_what_was_sent() {
    play(async {
        let mut stage = Stage::new().await;
        stage
            .restart_with(|_, outside| outside.pages = Arc::new(Pages))
            .await;
        let most = 2 * MEGABYTE + MEGABYTE / 4;
        for hostile in ["\"", "'", "<"] {
            let body = hostile.repeat(MEGABYTE);
            let answer = stage.ask(from_a_stranger(body)).await;
            assert_eq!(answer.status(), 413, "{hostile}");
            assert!(answer.body().len() < 1000);
        }
        for letter in ["%22", "%26", "%C3%A9", "a"] {
            let body = format!("text={}", letter.repeat((MEGABYTE - 5) / letter.len()));
            let answer = stage.ask(from_a_stranger(body)).await;
            assert_eq!(answer.status(), 409, "{letter}");
            let length = answer.body().len();
            assert!(
                (MEGABYTE / 4..=most).contains(&length),
                "{letter}: {length}"
            );
        }
        // We may never say that a save which was sent was not saved.
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let why = "the app died".to_owned();
        stage
            .watch
            .plan("/", Plan::Fails(DialError::NoAnswer { why }));
        let body = format!("_form_id={form}&text={}", "\"".repeat(MEGABYTE - 100));
        let answer = tab.post("/", &body).await;
        assert_eq!(answer.status(), 502);
        assert!(text(&answer).contains("know whether this was saved"));
        assert!(answer.body().len() < 1000);
    });
}

/// Sessions cost nothing here, so views are counted for each person. Signing out freed nothing before.
#[test]
fn one_person_with_many_sessions_locks_nobody_out() {
    play(async {
        let stage = Stage::new().await;
        let ben = stage.opens(BEN, Show::Current).await;
        for number in 0..64 {
            let key = stage.signs_in(ANA, &format!("session {number}")).await;
            for _ in 0..65 {
                stage.router.view(&key, Show::Current).await.unwrap();
            }
        }
        ben.shows("/").await;
        stage.opens(BEN, Show::Current).await.shows("/").await;
        stage.opens(ANA, Show::Current).await.shows("/").await;
    });
}

fn in_a_new_tab(mut request: Request<Vec<u8>>) -> Request<Vec<u8>> {
    let document = HeaderValue::from_static("document");
    request.headers_mut().insert("sec-fetch-dest", document);
    request
}

/// Ctrl and a click on "Save". Chromium sends it without our cookie, and Firefox with it.
#[test]
fn a_save_in_a_new_tab_gives_the_text_back() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let given_back = OurPage::GivenBack {
            why: GivenBack::FormOver,
            typed: hello().unwrap(),
        };
        let save = || in_a_new_tab(tab.save("/steps", &format!("_form_id={form}&text=hello")));
        let mut without = save();
        without.headers_mut().remove("cookie");
        for request in [save(), without] {
            assert_eq!(stage.ours(&stage.ask(request).await), given_back);
        }
        // Another page made this one, so there is nothing to give back to it.
        let mut foreign = save();
        let evil = HeaderValue::from_static("https://evil.test");
        foreign.headers_mut().insert("origin", evil);
        assert_eq!(stage.ours(&stage.ask(foreign).await), OurPage::NotOpen);
        let mut elsewhere = in_a_new_tab(tab.page("/"));
        let name = HeaderValue::from_static("evil.test");
        elsewhere.headers_mut().insert("host", name);
        assert_eq!(stage.ours(&stage.ask(elsewhere).await), OurPage::NotOpen);
        assert_eq!(stage.watch.sent().len(), 1);
    });
}

/// "Try again in a moment" has to be possible.
#[test]
fn a_code_is_used_up_only_when_the_cookie_goes_out() {
    play(async {
        let stage = Stage::new().await;
        for call in [LiveCall::Session, LiveCall::Access] {
            let view = stage.view(ANA, Show::Current).await.unwrap();
            stage.live.faults.next(call, LiveFault::Fails);
            assert_eq!(stage.ask(enter(&view)).await.status(), 502, "{call:?}");
            let tab = stage.enter(view.clone()).await;
            tab.shows("/").await;
            let again = stage.ask(enter(&view)).await;
            assert_eq!(stage.ours(&again), OurPage::NotOpen);
        }
    });
}

/// Two requests with the same code are on their way at once. Only one browser gets in.
#[test]
fn a_code_lets_only_one_of_two_in() {
    play(async {
        let stage = Stage::new().await;
        let view = stage.view(ANA, Show::Current).await.unwrap();
        stage.turns.hold(true);
        let go_on = async {
            settle().await;
            // The code was still good when they came, so both are past the door.
            assert_eq!(stage.turns.waiting().len(), 2);
            stage.turns.hold(false);
        };
        let ask = || stage.ask(enter(&view));
        let (one, other, ()) = tokio::join!(ask(), ask(), go_on);
        let mut both = [one, other];
        both.sort_by_key(|answer| answer.status());
        assert_eq!(both[0].status(), 303);
        // As at the door when somebody has used the code before.
        assert_eq!(stage.ours(&both[1]), OurPage::NotOpen);
    });
}
