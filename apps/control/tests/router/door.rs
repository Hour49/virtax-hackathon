//! What everybody hears who has no key to an address, or one that doesn't fit.

use crate::stage::{ANA, BEN, HOST, NICO, Stage, Tab, ZOE, enter, play};
use control::router::{OurPage, Show};
use http::{HeaderMap, Method, Request, Response, StatusCode};
use yours_core::ports::live::LiveStore;

/// Some of these pages are open, and others never were. Nobody may learn from the answer which.
#[test]
fn the_door_says_the_same_to_everybody_and_for_every_address() {
    play(async {
        let mut stage = Stage::new().await;
        let view = stage.view(ANA, Show::Current).await.unwrap();
        let tab = stage.enter(view.clone()).await;
        let ben = stage.opens(BEN, Show::Current).await;
        let changed = |change: &dyn Fn(&mut HeaderMap)| {
            let mut request = tab.page("/steps");
            change(request.headers_mut());
            request
        };
        let requests = [
            // Ana has it open, and these are not hers.
            changed(&|headers| drop(headers.remove("cookie"))),
            changed(&|headers| drop(headers.insert("cookie", ben.cookie.parse().unwrap()))),
            // Its code has let her in already.
            enter(&view),
            // There never was one.
            changed(&|headers| drop(headers.insert("host", "0123.yours.test".parse().unwrap()))),
        ];
        let mut answers = vec![];
        for request in requests {
            answers.push(stage.ask(request).await);
        }
        // It was open until our program started again.
        stage.restart().await;
        answers.push(stage.ask(tab.page("/steps")).await);
        for answer in &answers {
            assert_eq!(stage.ours(answer), OurPage::NotOpen);
            assert_eq!(answer.status(), answers[0].status());
            assert_eq!(answer.headers(), answers[0].headers());
        }
        assert!(stage.watch.leases().is_empty());
    });
}

const NO_KEY: &str = "theme=dark";

/// Everything that somebody can send there. The address and the cookie come from the tab.
fn requests(tab: &Tab) -> Vec<(&'static str, Request<Vec<u8>>)> {
    let page = |dest: Option<&str>| {
        let mut request = tab.page("/steps");
        match dest {
            Some(dest) => request
                .headers_mut()
                .insert("sec-fetch-dest", dest.parse().unwrap()),
            None => request.headers_mut().remove("sec-fetch-dest"),
        };
        request
    };
    let save = |header: &'static str, value: Option<&str>| {
        let mut request = tab.save("/steps", "text=hello");
        match value {
            Some(value) => request.headers_mut().insert(header, value.parse().unwrap()),
            None => request.headers_mut().remove(header),
        };
        request
    };
    let with = |mut request: Request<Vec<u8>>, method: Method| {
        *request.method_mut() = method;
        request
    };
    vec![
        ("the frame", page(Some("iframe"))),
        ("an old browser", page(None)),
        ("a tab of its own", page(Some("document"))),
        ("a picture", page(Some("image"))),
        ("a script", page(Some("empty"))),
        (
            "a guessed code",
            tab.page(&format!("/_enter?code={}", "0".repeat(32))),
        ),
        ("only the headers", with(page(Some("iframe")), Method::HEAD)),
        ("a form", save("accept", Some("text/html"))),
        (
            "a form in a new tab",
            save("sec-fetch-dest", Some("document")),
        ),
        (
            "a form of another type",
            save("content-type", Some("text/plain")),
        ),
        (
            "a form from elsewhere",
            save("origin", Some("https://evil.test")),
        ),
        ("a form from nowhere", save("origin", None)),
        ("too many fields", tab.save("/steps", &"a&".repeat(1001))),
        ("too large", tab.save("/steps", &"a".repeat((1 << 20) + 1))),
    ]
}

type Said = (StatusCode, HeaderMap, Option<OurPage>);

/// A redirect has no page.
fn said(stage: &Stage, answer: &Response<Vec<u8>>) -> Said {
    let page = (answer.status() != StatusCode::SEE_OTHER).then(|| stage.ours(answer));
    (answer.status(), answer.headers().clone(), page)
}

/// Each kind of request, at each kind of address: the answer is the one of an address that never was.
#[test]
fn nobody_without_the_key_learns_anything_about_an_address() {
    play(async {
        let stage = Stage::new().await;
        stage.tries(ANA, "steps").await;
        let open = stage.opens(ANA, Show::Current).await;
        let trial = stage.opens(ANA, Show::Trial).await;
        let ben = stage.opens(BEN, Show::Current).await;
        let key = stage.signs_in(ZOE, "the session of Zoe").await;
        let view = stage.router.view(&key, Show::Current).await.unwrap();
        let signed_out = stage.enter(view).await;
        stage.live.end_session(&key).await.unwrap();
        let pushed_out = stage.opens(NICO, Show::Current).await;
        for _ in 0..32 {
            stage.view(NICO, Show::Current).await.unwrap();
        }
        // These two are what they should be. Their own people hear it, and nobody else.
        let hears = |tab: &Tab| {
            let request = tab.page("/steps");
            let stage = stage.clone();
            async move { stage.ours(&stage.ask(request).await) }
        };
        assert_eq!(hears(&signed_out).await, OurPage::SignedOut { typed: None });
        assert_eq!(hears(&pushed_out).await, OurPage::Moved);

        let mut never = open.clone();
        never.view.address = format!("{}.{HOST}", "0123456789abcdef".repeat(2));
        let at = |tab: &Tab, cookie: &str| {
            let mut tab = tab.clone();
            tab.cookie = cookie.to_owned();
            tab
        };
        let places = [
            ("open, no key", at(&open, NO_KEY)),
            ("open, the key of somebody else", at(&open, &ben.cookie)),
            (
                "open, the key of their own other page",
                at(&open, &trial.cookie),
            ),
            ("a trial", at(&trial, NO_KEY)),
            ("signed out", at(&signed_out, NO_KEY)),
            ("pushed out", at(&pushed_out, &open.cookie)),
        ];
        let mut compared = 0;
        for (what, request) in requests(&at(&never, NO_KEY)) {
            let expected = said(&stage, &stage.ask(request).await);
            for (place, tab) in &places {
                let mut same = requests(tab);
                same.retain(|(name, _)| *name == what);
                let (_, request) = same.remove(0);
                let got = said(&stage, &stage.ask(request).await);
                assert_eq!(got, expected, "{what}, {place}");
                compared += 1;
            }
        }
        assert_eq!(compared, 14 * 6);
        assert!(stage.watch.leases().is_empty());
        stage.watch.assert_clean();
    });
}
