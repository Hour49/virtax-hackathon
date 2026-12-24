//! A form works only from our own page on `manage`, for one session and one deed.

use crate::browser::{APP, MANAGE};
use crate::site::{PAGE, Stand, YES};
use crate::stage::{ANA, BEN, play};
use control::frame::{FORM_ID, SIGN_OUT};
use http::{HeaderValue, Request};

type Change = fn(&mut Request<Vec<u8>>);

pub const FROM_ELSEWHERE: [(&str, Change); 11] = [
    ("no origin", |r| drop(r.headers_mut().remove("origin"))),
    ("null", |r| origin(r, "null")),
    ("the app in the frame", |r| {
        origin(r, "https://0123.yours.test")
    }),
    // They are ours too, and have no such form.
    ("app", |r| origin(r, "https://app.yours.test")),
    ("try", |r| origin(r, "https://try.yours.test")),
    ("http", |r| origin(r, "http://manage.yours.test")),
    ("a port", |r| origin(r, "https://manage.yours.test:81")),
    ("a longer name", |r| {
        origin(r, "https://manage.yours.test.evil.test")
    }),
    ("two origins", |r| {
        let evil = HeaderValue::from_static("https://evil.test");
        r.headers_mut().append("origin", evil);
    }),
    ("text", |r| {
        let kind = HeaderValue::from_static("text/plain");
        r.headers_mut().insert("content-type", kind);
    }),
    ("no kind", |r| {
        drop(r.headers_mut().remove("content-type"));
    }),
];

fn origin(request: &mut Request<Vec<u8>>, value: &'static str) {
    let value = HeaderValue::from_static(value);
    request.headers_mut().insert("origin", value);
}

#[test]
fn our_own_button_works_and_the_page_comes_again() {
    play(async {
        let stand = Stand::new().await;
        let mut ana = stand.ours.browser();
        ana.signs_in(ANA).await;
        let form = ana.open(MANAGE, PAGE).await.form_id(YES);
        let mut request = ana.post(MANAGE, YES, &[(FORM_ID, &form)]);
        // Browsers may add this.
        let kind = "application/x-www-form-urlencoded; charset=UTF-8";
        let kind = HeaderValue::from_static(kind);
        request.headers_mut().insert("content-type", kind);
        let page = ana.send(request).await;
        assert_eq!((page.status, page.path.as_str()), (200, PAGE));
        assert_eq!(ana.trail.last().unwrap(), &format!("{MANAGE}{PAGE}"));
        assert_eq!(stand.done(), 1);
    });
}

#[test]
fn nobody_else_can_press_it() {
    play(async {
        let stand = Stand::new().await;
        let mut ana = stand.ours.browser();
        ana.signs_in(ANA).await;
        let form = ana.open(MANAGE, PAGE).await.form_id(YES);
        for (name, change) in FROM_ELSEWHERE {
            let mut request = ana.post(MANAGE, YES, &[(FORM_ID, &form)]);
            change(&mut request);
            let page = ana.send(request).await;
            assert_eq!(page.status, 403, "{name}");
            assert!(page.text().contains("Nothing was changed"), "{name}");
            assert_eq!(stand.done(), 0, "{name}");
        }
    });
}

#[test]
fn it_needs_the_field_of_this_session() {
    play(async {
        let stand = Stand::new().await;
        let (mut ana, mut again, mut ben) = (
            stand.ours.browser(),
            stand.ours.browser(),
            stand.ours.browser(),
        );
        ana.signs_in(ANA).await;
        again.signs_in(ANA).await;
        ben.signs_in(BEN).await;
        let right = ana.open(MANAGE, PAGE).await.form_id(YES);
        // It follows from the session, so the same page has the same one.
        assert_eq!(ana.open(MANAGE, PAGE).await.form_id(YES), right);
        let elsewhere = again.open(MANAGE, PAGE).await.form_id(YES);
        let of_ben = ben.open(MANAGE, PAGE).await.form_id(YES);
        let sign_out = ana.open(APP, "/").await.form_id(SIGN_OUT);
        let wrong = [
            vec![],
            vec![(FORM_ID, "")],
            vec![(FORM_ID, elsewhere.as_str())],
            vec![(FORM_ID, of_ben.as_str())],
            vec![(FORM_ID, sign_out.as_str())],
            vec![(FORM_ID, of_ben.as_str()), (FORM_ID, right.as_str())],
        ];
        for fields in wrong {
            let page = ana.send(ana.post(MANAGE, YES, &fields)).await;
            assert_eq!(page.status, 403, "{fields:?}");
            assert_eq!(stand.done(), 0, "{fields:?}");
        }
    });
}

/// The page is old, and there is a newer version now.
#[test]
fn it_is_for_exactly_one_deed() {
    play(async {
        let stand = Stand::new().await;
        let mut ana = stand.ours.browser();
        ana.signs_in(ANA).await;
        let form = ana.open(MANAGE, PAGE).await.form_id(YES);
        for other in ["yes steps-2", "no steps-1", "yes steps-11", "yes", ""] {
            stand.is_about(other);
            let page = ana.send(ana.post(MANAGE, YES, &[(FORM_ID, &form)])).await;
            assert_eq!(page.status, 403, "{other}");
            assert_eq!(stand.done(), 0, "{other}");
        }
        // Nor does a deed get the ID of our other button.
        stand.is_about("sign-out");
        let deed = ana.open(MANAGE, PAGE).await.form_id(YES);
        assert_ne!(deed, ana.open(APP, "/").await.form_id(SIGN_OUT));
        stand.is_about("yes steps-1");
        ana.send(ana.post(MANAGE, YES, &[(FORM_ID, &form)])).await;
        assert_eq!(stand.done(), 1);
    });
}
