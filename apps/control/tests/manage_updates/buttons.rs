//! A button works only from our own page, for this session, and for what that page showed.

use crate::browser::MANAGE;
use crate::office::{OWNER, Office, buttons, presses, record};
use crate::stage::{play, settle};
use control::frame::FORM_ID;
use control::manage::updates::{BEGIN, GO_ON, RELEASE, STOP, UPDATES};
use http::{HeaderValue, Method, Request};
use yours_core::version::{UpdateRecord, UpdateState};
use yours_testkit::build::version;
use yours_updates::run::{Now, Question};

type Change = fn(&mut Request<Vec<u8>>);

const FROM_ELSEWHERE: [(&str, Change); 9] = [
    ("no origin", |r| drop(r.headers_mut().remove("origin"))),
    ("null", |r| origin(r, "null")),
    ("the app in the frame", |r| {
        origin(r, "https://0123.yours.test")
    }),
    // Our own pages there have no such form, so it is not from us.
    ("app", |r| origin(r, "https://app.yours.test")),
    ("try", |r| origin(r, "https://try.yours.test")),
    ("http", |r| origin(r, "http://manage.yours.test")),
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
];

fn origin(request: &mut Request<Vec<u8>>, value: &'static str) {
    let value = HeaderValue::from_static(value);
    request.headers_mut().insert("origin", value);
}

/// It waits for the owner, so "stop" and "go on" are both there.
async fn waits() -> Office {
    let build = yours_testkit::build::built("steps").build.unwrap();
    let question = Question {
        version: version("steps"),
        new: version("steps-2"),
        build: build.hash,
    };
    let now = Now::WaitsForOwner(vec![question]);
    Office::during(UpdateState::Migrated, Some(now)).await
}

/// An office, a button on its page, and what the run hears when the owner presses it.
async fn each() -> [(Office, &'static str, String); 3] {
    [
        (Office::new().await, BEGIN, "begin release-2".to_owned()),
        (waits().await, STOP, format!("stop: {OWNER} stopped it")),
        (waits().await, GO_ON, "without the owner".to_owned()),
    ]
}

const FIELDS: [(&str, &str); 1] = [(RELEASE, "release-2")];

#[test]
fn the_owner_presses_a_button_and_sees_the_page_again() {
    play(async {
        for (office, button, heard) in each().await {
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, UPDATES).await.form_id(button);
            let page = presses(&mut owner, button, &form, &FIELDS).await;
            // By a redirect, so that a reload sends nothing.
            let last = owner.trail.last().unwrap();
            assert_eq!(*last, format!("{MANAGE}{UPDATES}"));
            assert_eq!((page.status, page.path.as_str()), (200, UPDATES));
            assert_eq!(office.said(), [heard], "{button}");
        }
    });
}

#[test]
fn nobody_else_can_press_it() {
    play(async {
        for (office, button, _) in each().await {
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, UPDATES).await.form_id(button);
            for (name, change) in FROM_ELSEWHERE {
                let fields = [(FORM_ID, form.as_str()), FIELDS[0]];
                let mut request = owner.post(MANAGE, button, &fields);
                change(&mut request);
                assert_eq!(owner.send(request).await.status, 403, "{button}: {name}");
                assert!(office.said().is_empty(), "{button}: {name}");
            }
        }
    });
}

#[test]
fn it_needs_the_id_of_this_session_and_of_this_button() {
    play(async {
        for (office, button, _) in each().await {
            let mut owner = office.person(OWNER).await;
            let page = owner.open(MANAGE, UPDATES).await;
            let right = page.form_id(button);
            // The same owner at another computer has another session.
            let mut elsewhere = office.person(OWNER).await;
            let of_other = elsewhere.open(MANAGE, UPDATES).await.form_id(button);
            assert_ne!(right, of_other);
            let mut wrong = vec![
                vec![],
                vec![(FORM_ID, "")],
                vec![(FORM_ID, of_other.as_str())],
                vec![(FORM_ID, of_other.as_str()), (FORM_ID, right.as_str())],
            ];
            let others = buttons(&page).into_iter().filter(|other| other != button);
            let others: Vec<_> = others.map(|other| page.form_id(&other)).collect();
            wrong.extend(others.iter().map(|id| vec![(FORM_ID, id.as_str())]));
            for fields in wrong {
                let fields = [fields, FIELDS.to_vec()].concat();
                let answer = owner.send(owner.post(MANAGE, button, &fields)).await;
                assert_eq!(answer.status, 403, "{button}: {fields:?}");
                assert!(office.said().is_empty(), "{button}: {fields:?}");
            }
        }
    });
}

/// The page was open for a long time. Meanwhile its update has ended, and somebody has begun another one.
#[test]
fn an_old_page_does_nothing_to_a_newer_update() {
    play(async {
        for button in [STOP, GO_ON] {
            let office = waits().await;
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, UPDATES).await.form_id(button);
            office
                .saves(&UpdateRecord {
                    cleared_up: true,
                    ..record("first", UpdateState::Stopped)
                })
                .await;
            let answer = presses(&mut owner, button, &form, &[]).await;
            assert_eq!(answer.status, 403, "{button}: none is there");
            office.saves(&record("second", UpdateState::Migrated)).await;
            let answer = presses(&mut owner, button, &form, &[]).await;
            assert_eq!(answer.status, 403, "{button}");
            assert!(office.said().is_empty(), "{button}");
            let new = owner.open(MANAGE, UPDATES).await.form_id(button);
            presses(&mut owner, button, &new, &[]).await;
            assert_eq!(office.said().len(), 1, "{button}: the new page works");
        }
    });
}

/// Otherwise a form that is sent once more would begin a stopped update again.
#[test]
fn begin_works_once() {
    play(async {
        let office = Office::new().await;
        let mut owner = office.person(OWNER).await;
        let form = owner.open(MANAGE, UPDATES).await.form_id(BEGIN);
        presses(&mut owner, BEGIN, &form, &FIELDS).await;
        assert_eq!(office.said().len(), 1);
        office
            .saves(&UpdateRecord {
                cleared_up: true,
                ..record("first", UpdateState::Stopped)
            })
            .await;
        let again = presses(&mut owner, BEGIN, &form, &FIELDS).await;
        assert_eq!(again.status, 403);
        assert!(office.said().is_empty());
    });
}

/// A link, a picture or a prefetch is a GET.
#[test]
fn only_a_form_changes_something() {
    play(async {
        for (office, button, _) in each().await {
            let mut owner = office.person(OWNER).await;
            let form = owner.open(MANAGE, UPDATES).await.form_id(button);
            for method in [Method::GET, Method::HEAD, Method::PUT] {
                let path = format!("{button}?{FORM_ID}={form}&{RELEASE}=release-2");
                let mut request = owner.get(MANAGE, &path);
                *request.method_mut() = method.clone();
                let answer = owner.send(request).await;
                assert_eq!(answer.status, 404, "{method} {button}");
            }
            settle().await;
            assert!(office.said().is_empty(), "{button}");
        }
    });
}

#[test]
fn what_is_no_release_id_reaches_nobody() {
    play(async {
        let office = Office::new().await;
        let mut owner = office.person(OWNER).await;
        let form = owner.open(MANAGE, UPDATES).await.form_id(BEGIN);
        for wrong in ["", "Release 2", "../release-2", crate::browser::NASTY] {
            let page = presses(&mut owner, BEGIN, &form, &[(RELEASE, wrong)]).await;
            assert_eq!(page.status, 400, "{wrong}");
        }
        let two = [(RELEASE, "release-2"), (RELEASE, "release-3")];
        for fields in [&[][..], &two] {
            let page = presses(&mut owner, BEGIN, &form, fields).await;
            assert_eq!(page.status, 400, "{fields:?}");
        }
        assert!(office.said().is_empty());
        // Somebody who copies the ID gets spaces with it.
        presses(&mut owner, BEGIN, &form, &[(RELEASE, " release-2\r\n")]).await;
        assert_eq!(office.said(), ["begin release-2"]);
    });
}
