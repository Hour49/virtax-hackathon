//! Who gets which page, and for how long.

use crate::stage::*;
use control::manage::updates::shown::{Side, Which};
use control::shell::site::{NoAnswer, Site};
use http::Method;
use std::collections::BTreeSet;
use yours_core::ports::kept_pages::{KeptPages, KeptPagesError};
use yours_testkit::build::{update, version};
use yours_testkit::kept_pages::KeptCall;
use yours_testkit::run;

#[test]
fn a_frame_gets_its_page_and_its_style_files_as_they_were() {
    let stage = Stage::new();
    for (side, path, html) in [
        (Side::Old, "/messages?of=me", OLD),
        (Side::New, "/messages/new", NEW),
    ] {
        let address = stage.pages.address(which(side));
        let host = host_of(&address);
        assert!(host.ends_with(".yours.test:8443"), "{host}");
        let (cookie, goes_to) = stage.enters(&address);
        // Its style files are found from there, also those with a relative address.
        assert_eq!(goes_to, path);
        // More than once: somebody may load the frame again.
        for _ in 0..2 {
            let page = stage.asks(host, path, &cookie);
            assert_eq!((page.status().as_u16(), body(&page).as_str()), (200, html));
            assert_eq!(value(&page, "content-type"), "text/html; charset=utf-8");
        }
        for (path, text) in [("/style.css?v=1", "p{color:red}"), ("/more/base.css", "")] {
            let file = stage.asks(host, path, &cookie);
            assert_eq!((file.status().as_u16(), body(&file).as_str()), (200, text));
            assert_eq!(value(&file, "content-type"), "text/css; charset=utf-8");
        }
        // A link of the page leads nowhere, and never to an app.
        for path in [
            "/",
            "/style.css",
            "/more/base.css?x",
            "/messages",
            "/_enter",
        ] {
            let answer = stage.asks(host, path, &cookie);
            assert_eq!(answer.status(), 404, "{path}");
            assert!(!body(&answer).contains(html), "{path}");
        }
    }
    assert!(stage.asked_the_router().is_empty());
}

/// Both sides are from the same version, and still neither can read the other one.
#[test]
fn each_address_has_a_cookie_of_its_own_that_only_the_code_gives() {
    let stage = Stage::new();
    let old = stage.pages.address(which(Side::Old));
    let new = stage.pages.address(which(Side::New));
    assert_ne!(old.origin, new.origin);
    assert_ne!(old.enter.expose(), new.enter.expose());
    let label = host_of(&old).split('.').next().unwrap();
    assert!(label.len() >= 32, "an address that can be guessed: {label}");
    assert!(!old.enter.expose().contains(label));

    // Nobody has used this one yet, but it is for the other address.
    assert_refused(&stage, host_of(&old), new.enter.expose(), "");
    let answer = stage.asks(host_of(&old), old.enter.expose(), "");
    let cookie = value(&answer, "set-cookie").to_lowercase();
    let mut words: Vec<_> = cookie.split("; ").skip(1).collect();
    words.sort_unstable();
    let expected = [
        "httponly",
        "partitioned",
        "path=/",
        "samesite=none",
        "secure",
    ];
    assert_eq!(words, expected);
    assert!(cookie.starts_with("__host-"), "{cookie}");
    let its = value(&answer, "set-cookie");
    let its = its.split(';').next().unwrap();
    let (name, secret) = its.split_once('=').unwrap();
    assert!(!secret.contains(label) && !old.enter.expose().contains(secret));

    // The code worked once, and it is the one of this address.
    assert_refused(&stage, host_of(&old), old.enter.expose(), "");
    assert_refused(&stage, host_of(&new), old.enter.expose(), "");
    let twice = format!("{its}; {its}");
    let longer = format!("{its}0");
    let nothing = format!("{name}=");
    for cookie in ["", &nothing, &longer, &twice, "view=1"] {
        for path in ["/messages?of=me", "/style.css?v=1"] {
            assert_refused(&stage, host_of(&old), path, cookie);
        }
    }
    assert_refused(&stage, host_of(&new), "/messages/new", its);
    // None of that has used the other code up.
    stage.enters(&new);
    assert!(stage.asked_the_router().is_empty());
}

fn assert_refused(stage: &Stage, host: &str, path: &str, cookie: &str) {
    let answer = stage.asks(host, path, cookie);
    assert_eq!(answer.status(), 403, "{path} with {cookie}");
    assert_eq!(value(&answer, "set-cookie"), "");
    let text = body(&answer);
    assert!(!text.contains("color:red") && !text.contains("doctype html><link"));
}

#[test]
fn a_code_works_for_a_minute_and_an_address_for_ten() {
    let stage = Stage::new();
    let late = stage.pages.address(which(Side::Old));
    let early = stage.pages.address(which(Side::Old));
    stage.clock.pass(59);
    let (cookie, path) = stage.enters(&early);
    stage.clock.pass(1);
    assert_refused(&stage, host_of(&late), late.enter.expose(), "");
    stage.clock.pass(600 - 61);
    assert_eq!(stage.asks(host_of(&early), &path, &cookie).status(), 200);
    stage.clock.pass(1);
    // Nobody knows it any more, so it is like any other address.
    assert!(stage.asked_the_router().is_empty());
    let answer = stage.asks(host_of(&early), &path, &cookie);
    assert_eq!(answer.status(), 418);
    assert_eq!(stage.asked_the_router().len(), 1);
}

/// An owner who looks again and again fills only this, and the newest look works.
#[test]
fn one_address_too_many_ends_the_oldest() {
    let stage = Stage::with(|settings| settings.most = 3);
    let all: Vec<_> = (0..5)
        .map(|_| stage.pages.address(which(Side::New)))
        .collect();
    let hosts: BTreeSet<_> = all.iter().map(host_of).collect();
    assert_eq!(hosts.len(), 5);
    for (number, address) in all.iter().enumerate() {
        let answer = stage.asks(host_of(address), address.enter.expose(), "");
        let expected = if number < 2 { 418 } else { 303 };
        assert_eq!(answer.status().as_u16(), expected, "{number}");
    }
}

/// The program keeps no page itself. So what is removed can't be opened any more, not even by a frame that
/// is still there.
#[test]
fn a_page_that_was_removed_is_gone_at_once() {
    let stage = Stage::new();
    let address = stage.pages.address(which(Side::Old));
    let (cookie, path) = stage.enters(&address);
    let status = || {
        let paths = [path.as_str(), "/style.css?v=1"];
        paths.map(|path| {
            stage
                .asks(host_of(&address), path, &cookie)
                .status()
                .as_u16()
        })
    };
    assert_eq!(status(), [200, 200]);
    // The next try has pages of its own.
    run(stage.kept.keep(&kept(2))).unwrap();
    assert_eq!(status(), [404, 404]);
    run(stage.kept.keep(&kept(1))).unwrap();
    assert_eq!(status(), [200, 200]);
    run(stage.kept.remove(&update("first"))).unwrap();
    assert_eq!(status(), [404, 404]);
}

#[test]
fn an_address_for_a_page_that_is_not_there_shows_nothing() {
    let stage = Stage::new();
    for wrong in [
        Which {
            pair: 1,
            ..which(Side::Old)
        },
        Which {
            version: version("dark"),
            ..which(Side::Old)
        },
        Which {
            update: update("second"),
            ..which(Side::Old)
        },
        Which {
            build: build(2),
            ..which(Side::Old)
        },
    ] {
        let address = stage.pages.address(wrong.clone());
        let answer = stage.asks(host_of(&address), address.enter.expose(), "");
        assert_eq!(answer.status(), 404, "{wrong:?}");
    }
}

#[test]
fn a_failure_of_the_store_is_no_page_and_no_reason() {
    let stage = Stage::new();
    let address = stage.pages.address(which(Side::Old));
    let (cookie, path) = stage.enters(&address);
    let why = "the reason".to_owned();
    let error = KeptPagesError::Failed { why };
    stage.kept.faults.next(KeptCall::Read, error);
    let answer = stage.asks(host_of(&address), &path, &cookie);
    assert_eq!(answer.status(), 502);
    assert!(!body(&answer).contains("the reason"));
    assert_eq!(stage.asks(host_of(&address), &path, &cookie).status(), 200);
}

/// Nothing can be sent to such a page, and nobody opens it outside of our frame.
#[test]
fn only_a_frame_reads_it() {
    let stage = Stage::new();
    let address = stage.pages.address(which(Side::Old));
    let host = host_of(&address);
    let outside = |path: &str, cookie: &str| {
        let mut request = get(host, path, cookie);
        let document = "document".parse().unwrap();
        request.headers_mut().insert("sec-fetch-dest", document);
        stage.answers(request).status().as_u16()
    };
    // It doesn't use the code up either.
    assert_eq!(outside(address.enter.expose(), ""), 403);
    let (cookie, path) = stage.enters(&address);
    assert_eq!(outside(&path, &cookie), 403);
    for method in [Method::POST, Method::HEAD, Method::PUT, Method::OPTIONS] {
        let request = with_method(get(host, &path, &cookie), method.clone());
        let answer = stage.answers(request);
        assert_eq!(answer.status(), 404, "{method}");
        assert!(!body(&answer).contains(OLD), "{method}");
    }
    assert_eq!(stage.asks(host, &path, &cookie).status(), 200);
}

/// Everything else belongs to the router, as before. It never hears of ours: it would answer for an app.
#[test]
fn every_other_address_goes_to_the_router() {
    let stage = Stage::new();
    let address = stage.pages.address(which(Side::Old));
    let other = "0123.yours.test:8443";
    let post = with_method(get(other, "/save?x=1", "a=b"), Method::POST);
    assert_eq!(stage.answers(post.clone()).status(), 418);
    let (head, _) = post.into_parts();
    let early = stage.pages.before_the_body(&head).unwrap();
    assert_eq!(early.status(), 418);
    let late = stage.pages.in_place_of_an_answer(&head, NoAnswer::TooSlow);
    assert_eq!(late.status(), 418);
    let expected = [
        format!("POST /save?x=1 {other}"),
        format!("before the body {other}"),
        format!("in place of an answer {other}"),
    ];
    assert_eq!(stage.asked_the_router(), expected);

    let (head, _) = get(host_of(&address), "/", "").into_parts();
    assert!(stage.pages.before_the_body(&head).is_none());
    for why in [
        NoAnswer::TooLarge,
        NoAnswer::TooSlow,
        NoAnswer::Malformed,
        NoAnswer::Panicked,
    ] {
        let answer = stage.pages.in_place_of_an_answer(&head, why);
        assert!(!answer.status().is_success(), "{why:?}");
        assert_eq!(value(&answer, "connection"), "close", "{why:?}");
    }
    assert!(stage.asked_the_router().is_empty());
}
