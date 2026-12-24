//! What a browser may do with such a page. A real one is asked by hand (spec 03).

use crate::stage::*;
use control::manage::updates::shown::Side;
use control::shell::site::{NoAnswer, Site};
use http::Response;
use std::collections::BTreeMap;
use yours_core::ports::kept_pages::KeptPagesError;
use yours_testkit::kept_pages::KeptCall;

fn directives(policy: &str) -> BTreeMap<&str, &str> {
    let parts = policy.split(';').map(str::trim);
    let parts: Vec<_> = parts
        .map(|one| one.split_once(' ').unwrap_or((one, "")))
        .collect();
    let all: BTreeMap<_, _> = parts.iter().copied().collect();
    assert_eq!(all.len(), parts.len(), "{policy}");
    all
}

/// The page has nothing to do but to be looked at. So it gets nothing else: no script, no form, no picture
/// from an address, no frame in it, and only our own page around it.
fn assert_closed(answer: &Response<Vec<u8>>) {
    let policy = value(answer, "content-security-policy");
    let expected = [
        ("default-src", "'none'"),
        ("style-src", "'self' 'unsafe-inline'"),
        ("img-src", "data:"),
        ("form-action", "'none'"),
        ("base-uri", "'none'"),
        ("frame-ancestors", "https://manage.yours.test:8443"),
        ("sandbox", "allow-same-origin"),
    ];
    assert_eq!(directives(&policy), expected.into());
    for (name, expected) in [
        ("connection-allowlist", "(response-origin); redirects=allow"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        ("refresh", ""),
        ("link", ""),
    ] {
        assert_eq!(value(answer, name), expected, "{name}");
    }
}

#[test]
fn every_answer_is_closed() {
    let stage = Stage::new();
    let address = stage.pages.address(which(Side::Old));
    let host = host_of(&address);
    assert_closed(&stage.asks(host, address.enter.expose(), ""));
    // The code is used up.
    let refused = stage.asks(host, address.enter.expose(), "");
    assert_eq!(refused.status(), 403);
    assert_closed(&refused);

    let address = stage.pages.address(which(Side::New));
    let host = host_of(&address);
    let (cookie, path) = stage.enters(&address);
    for (path, status) in [
        (path.as_str(), 200),
        ("/style.css?v=1", 200),
        ("/other", 404),
    ] {
        let answer = stage.asks(host, path, &cookie);
        assert_eq!(answer.status().as_u16(), status);
        assert_closed(&answer);
    }
    let why = "no disk".to_owned();
    let error = KeptPagesError::Failed { why };
    stage.kept.faults.next(KeptCall::Read, error);
    assert_closed(&stage.asks(host, &path, &cookie));
    let (head, _) = get(host, "/", "").into_parts();
    assert_closed(&stage.pages.in_place_of_an_answer(&head, NoAnswer::TooSlow));
}
