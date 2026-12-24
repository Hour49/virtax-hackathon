//! Our buttons work only from our own page, and only with the ID that this browser got.

use crate::browser::{APP, MANAGE, Ours, TRY};
use crate::stage::{ANA, play};
use control::frame::{FORM_ID, SIGN_IN, SIGN_OUT};
use http::{HeaderValue, Method, Request};

type Change = fn(&mut Request<Vec<u8>>);

const FROM_ELSEWHERE: [(&str, Change); 10] = [
    ("no origin", |r| drop(r.headers_mut().remove("origin"))),
    ("null", |r| origin(r, "null")),
    ("the app in the frame", |r| {
        origin(r, "https://0123.yours.test")
    }),
    ("try", |r| origin(r, "https://try.yours.test")),
    ("the host itself", |r| origin(r, "https://yours.test")),
    ("http", |r| origin(r, "http://app.yours.test")),
    ("a port", |r| origin(r, "https://app.yours.test:81")),
    ("a longer name", |r| {
        origin(r, "https://app.yours.test.evil.test")
    }),
    ("two origins", |r| {
        let evil = HeaderValue::from_static("https://evil.test");
        r.headers_mut().append("origin", evil);
    }),
    ("text", |r| {
        let kind = HeaderValue::from_static("text/plain");
        r.headers_mut().insert("content-type", kind);
    }),
];

fn origin(request: &mut Request<Vec<u8>>, value: &'static str) {
    let value = HeaderValue::from_static(value);
    request.headers_mut().insert("origin", value);
}

#[test]
fn nobody_else_can_press_our_buttons() {
    play(async {
        let ours = Ours::new().await;
        let mut visitor = ours.browser();
        let form = visitor.open(APP, "/").await.form_id(SIGN_IN);
        for (name, change) in FROM_ELSEWHERE {
            let mut request = visitor.post(APP, SIGN_IN, &[(FORM_ID, &form), ("person", ANA)]);
            change(&mut request);
            assert_eq!(visitor.send(request).await.status, 403, "{name}");
            assert_eq!(visitor.person(APP).await, None, "{name}");
        }
        visitor.signs_in(ANA).await;
        let form = visitor.open(APP, "/").await.form_id(SIGN_OUT);
        for (name, change) in FROM_ELSEWHERE {
            let mut request = visitor.post(APP, SIGN_OUT, &[(FORM_ID, &form)]);
            change(&mut request);
            assert_eq!(visitor.send(request).await.status, 403, "{name}");
            assert_eq!(visitor.person(APP).await.as_deref(), Some(ANA), "{name}");
        }
    });
}

#[test]
fn a_button_needs_the_form_id_of_this_browser() {
    play(async {
        let ours = Ours::new().await;
        let (mut ana, mut ben, mut stranger) = (ours.browser(), ours.browser(), ours.browser());
        ana.signs_in(ANA).await;
        ben.signs_in("pupil-2").await;
        let right = ana.open(APP, "/").await.form_id(SIGN_OUT);
        let of_ben = ben.open(APP, "/").await.form_id(SIGN_OUT);
        let of_nobody = stranger.open(APP, "/").await.form_id(SIGN_IN);
        let wrong = [
            vec![],
            vec![(FORM_ID, "")],
            vec![(FORM_ID, of_ben.as_str())],
            vec![(FORM_ID, of_nobody.as_str())],
            vec![(FORM_ID, of_ben.as_str()), (FORM_ID, right.as_str())],
        ];
        for fields in wrong {
            let answer = ana.send(ana.post(APP, SIGN_OUT, &fields)).await;
            assert_eq!(answer.status, 403, "{fields:?}");
            assert_eq!(ana.person(APP).await.as_deref(), Some(ANA), "{fields:?}");
        }
        // Otherwise somebody could sign a visitor in as a person of their choice.
        for fields in [vec![], vec![(FORM_ID, of_ben.as_str())]] {
            let fields = [fields, vec![("person", ANA)]].concat();
            let answer = stranger.send(stranger.post(APP, SIGN_IN, &fields)).await;
            assert_eq!(answer.status, 403, "{fields:?}");
            assert_eq!(stranger.person(APP).await, None);
        }
        ana.send(ana.post(APP, SIGN_OUT, &[(FORM_ID, &right)]))
            .await;
        assert_eq!(ana.person(APP).await, None);
    });
}

/// A link, a picture or a prefetch is a GET. It never changes anything.
#[test]
fn only_a_form_changes_something() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        let form = ana.open(APP, "/").await.form_id(SIGN_OUT);
        for method in [Method::GET, Method::HEAD, Method::PUT] {
            let path = format!("{SIGN_OUT}?{FORM_ID}={form}");
            for path in [SIGN_OUT, path.as_str()] {
                let mut request = ana.get(APP, path);
                *request.method_mut() = method.clone();
                let answer = ana.send(request).await;
                assert!([404, 405].contains(&answer.status), "{method} {path}");
                assert_eq!(ana.person(APP).await.as_deref(), Some(ANA));
            }
        }
    });
}

#[test]
fn unknown_addresses_and_paths_show_nothing() {
    play(async {
        let ours = Ours::new().await;
        let mut ana = ours.browser();
        ana.signs_in(ANA).await;
        let odd = "/%3Cscript%3Emark?mark=<mark>";
        for path in [
            odd.replace(['<', '>'], ""),
            "/sign-in".into(),
            "//evil.test".into(),
        ] {
            let page = ana.open(APP, &path).await;
            assert!([400, 404, 405].contains(&page.status), "{path}");
            assert!(!page.html.contains("mark"), "{}", page.html);
            assert!(!page.has_frame(), "{path}");
        }
        for host in [
            "yours.test",
            "evil.test",
            "app.yours.test.evil.test",
            "0123.yours.test",
        ] {
            let mut request = ana.get(APP, "/");
            let name = HeaderValue::from_str(host).unwrap();
            request.headers_mut().insert("host", name);
            let page = ana.send(request).await;
            assert_eq!(page.status, 404, "{host}");
            assert!(!page.has_frame(), "{host}");
        }
    });
}
