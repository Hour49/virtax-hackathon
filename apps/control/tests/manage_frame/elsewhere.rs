//! A form for `manage` that doesn't come from there. No button of ours may work then.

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
