//! The addresses of contract 2 (`guests/class-app-v2/stub/operations-v2.json`), beside those of contract 1.
//! What is refused in general, `data.rs` tests: both contracts go through the same door.

use crate::data::{assert_refused, body};
use crate::stage::{Classroom, MESSAGE, classroom};
use http::Method;
use serde_json::{Value, json};
use yours_access::{PageEnd, SaveUncertain};
use yours_core::formats::class_app_v1::Read;
use yours_core::ids::RequestId;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::serves::World;
use yours_testkit::build::{contract_2, extra, person, row, school_time};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;

const RECORD: &str = "/v2/extras/family-steps/assignment-5.step-1";
const NOTE: &str =
    r#"{"to":"teacher-1","about_pupil":"pupil-1","text":"My question","teacher_only":true}"#;
const TASK: &str = r#"{"class":"class-7a","title":"A task","instructions":"One sentence.","due_at":"2026-12-24T12:00:00Z"}"#;

/// On the data of release 2.
fn changed(who: &str) -> Classroom {
    let room = classroom(who);
    run(room.live.migrate(&World::Live, &[contract_2()])).unwrap();
    room
}

fn stored(room: &Classroom, read: &Read) -> Value {
    run(room
        .live
        .read_v2(&room.visitor.arrive(), read, school_time()))
    .unwrap()
}

#[test]
fn every_read_of_contract_2_gives_what_the_store_says() {
    let pupil = Some(person("pupil-1"));
    let cases = [
        ("/v2/me", Read::Me),
        ("/v2/assignments", Read::Assignments { class: None }),
        (
            "/v2/assignments?class=class-7a",
            Read::Assignments {
                class: Some("class-7a".to_owned().try_into().unwrap()),
            },
        ),
        (
            "/v2/submissions?pupil=pupil-1&assignment=2",
            Read::Submissions {
                assignment: Some(row(2)),
                pupil: pupil.clone(),
            },
        ),
        ("/v2/messages", Read::Messages { about_pupil: None }),
        (
            "/v2/messages?about_pupil=pupil-1",
            Read::Messages { about_pupil: pupil },
        ),
        (
            RECORD,
            Read::Extra(extra("family-steps", "assignment-5.step-1")),
        ),
    ];
    for who in ["pupil-1", "teacher-1"] {
        let room = changed(who);
        for (target, read) in &cases {
            let answer = room.send(room.read(target));
            assert_eq!(answer.status(), 200, "{who} {target}");
            assert_eq!(body(&answer), stored(&room, read), "{who} {target}");
        }
        // The old addresses still give the old names.
        let old = body(&room.send(room.read("/v1/assignments")));
        assert!(old["items"][0].get("deadline").is_some());
        assert!(old["items"][0].get("due_at").is_none());
    }
}

#[test]
fn every_save_of_contract_2_has_its_status_and_a_repeat_the_same_answer() {
    let work = r#"{"assignment":5,"work":"My work"}"#;
    let record = r#"{"value":{"done":[1,null]}}"#;
    for (who, method, target, sent, status) in [
        ("teacher-1", Method::POST, "/v2/assignments", TASK, 201),
        ("pupil-1", Method::POST, "/v2/submissions", work, 201),
        ("pupil-1", Method::POST, "/v2/messages", NOTE, 201),
        ("pupil-1", Method::PUT, RECORD, record, 200),
        ("pupil-1", Method::DELETE, RECORD, "", 204),
    ] {
        let room = changed(who);
        let send = || room.send(room.save(method.clone(), target, sent));
        let first = send();
        assert_eq!(first.status(), status, "{method} {target}");
        if status == 204 {
            assert!(first.body().is_empty());
        } else {
            let (saved, sent) = (body(&first), serde_json::from_str::<Value>(sent).unwrap());
            for (field, value) in sent.as_object().unwrap() {
                assert_eq!(saved[field], *value, "{target}");
            }
        }
        let again = send();
        assert_eq!(again.status(), first.status(), "{method} {target}");
        assert_eq!(again.body(), first.body(), "{method} {target}");
    }
}

/// Each contract has its own fields, and a field of the other one is not guessed at. The message is the one
/// that must never be shown by mistake.
#[test]
fn the_fields_of_one_contract_are_refused_in_the_other() {
    let task = |old: &str, new: &str| TASK.replace(old, new);
    let due = r#""due_at":"2026-12-24T12:00:00Z""#;
    let deadline = due.replace("due_at", "deadline");
    let note = |value: &str| NOTE.replace("true", value);
    let cases = [
        ("teacher-1", "/v2/assignments", task("due_at", "deadline")),
        ("teacher-1", "/v2/assignments", task(&format!(",{due}"), "")),
        (
            "teacher-1",
            "/v2/assignments",
            task(due, &format!("{due},{deadline}")),
        ),
        ("teacher-1", "/v2/assignments", task(due, r#""due_at":1"#)),
        ("teacher-1", "/v2/assignments", task("T12:00:00Z", "")),
        ("teacher-1", "/v2/assignments", task("12-24", "02-30")),
        ("teacher-1", "/v1/assignments", TASK.to_owned()),
        ("pupil-1", "/v2/messages", MESSAGE.to_owned()),
        ("pupil-1", "/v2/messages", note("null")),
        ("pupil-1", "/v2/messages", note("1")),
        ("pupil-1", "/v2/messages", note(r#""true""#)),
        ("pupil-1", "/v1/messages", NOTE.to_owned()),
        ("pupil-1", "/v1/messages", note("false")),
    ];
    for (who, target, sent) in cases {
        let room = changed(who);
        let list = || body(&room.send(room.read(&target.replace("v1", "v2"))));
        let before = list();
        let answer = room.send(room.save(Method::POST, target, &sent));
        assert_refused(&answer, &format!("{target} {sent}"));
        assert_eq!(list(), before, "{target} {sent}");
    }
}

#[test]
fn addresses_and_methods_that_contract_2_does_not_have_are_refused() {
    let room = changed("pupil-1");
    for target in [
        "/v2",
        "/v2/",
        "/v2/me/",
        "/V2/me",
        "/v02/me",
        "/v3/me",
        "/v2/v1/me",
        "/v2/upcoming",
        "/v2/messages?teacher_only=true",
        "/v2/me?all=1",
        "/v2/submissions?assignment=02",
        "/v2extras/family-steps/assignment-5.step-1",
        "/v2/extras/another-family/a",
    ] {
        assert_refused(&room.send(room.read(target)), target);
    }
    for (method, target) in [
        (Method::POST, "/v2/assignments/schedule"),
        (Method::POST, "/v2/messages?teacher_only=true"),
        (Method::PUT, "/v2/messages"),
        (Method::PATCH, "/v2/messages"),
        (Method::DELETE, "/v2/messages"),
    ] {
        let sent = if method == Method::DELETE { "" } else { NOTE };
        let answer = room.send(room.save(method.clone(), target, sent));
        assert_refused(&answer, &format!("{method} {target}"));
    }
    assert_eq!(room.send(room.read("/v2/me")).status(), 200);
}

/// As in contract 1: a page that only looks at something saves nothing.
#[test]
fn a_read_of_contract_2_is_no_save_and_a_save_needs_its_headers() {
    let room = changed("pupil-1");
    for name in ["x-app-step", "x-app-form-id"] {
        let mut save = room.save(Method::POST, "/v2/messages", NOTE);
        let value = save.headers_mut().remove(name).unwrap();
        assert_refused(&room.send(save), name);
        let mut read = room.read("/v2/me");
        read.headers_mut().insert(name, value);
        assert_refused(&room.send(read), name);
    }
}

/// Before the change nobody can tell that there will be a contract 2.
#[test]
fn before_the_change_contract_2_is_refused_like_any_other_address() {
    let room = classroom("pupil-1");
    let unknown = room.send(room.read("/v3/me"));
    let early = room.send(room.read("/v2/me"));
    assert_refused(&early, "/v2/me");
    assert_eq!(early.headers(), unknown.headers());
    let save = room.send(room.save(Method::POST, "/v2/messages", NOTE));
    assert_refused(&save, "/v2/messages");
}

/// A pupil's private message through the endpoint: the parent hears nothing of it, in either contract.
#[test]
fn a_private_message_is_not_in_the_answer_to_a_parent() {
    let answers = |has_note: bool| {
        let room = changed("parent-1");
        if has_note {
            let from = yours_testkit::build::Visitor::new("pupil-1").arrive();
            let write = yours_core::formats::class_app_v2::Write::CreateMessage(
                serde_json::from_str(NOTE).unwrap(),
            );
            let step = yours_testkit::build::step(1);
            run(room.live.save_v2(&from, step, &write, school_time())).unwrap();
        }
        ["v1", "v2"].map(|contract| {
            let answer = room.send(room.read(&format!("/{contract}/messages")));
            (answer.status(), body(&answer))
        })
    };
    let without = answers(false);
    assert_eq!(answers(true), without);
    assert_ne!(without[0].1["items"], json!([]));
}

#[test]
fn an_uncertain_save_of_contract_2_is_told_to_the_router() {
    let room = changed("pupil-1");
    room.live
        .faults
        .next(LiveCall::Save, LiveFault::LostButDone);
    let answer = room.send(room.save(Method::POST, "/v2/messages", NOTE));
    assert_refused(&answer, "a save without an answer");
    assert_eq!(room.live.faults.left(), 0);
    let page = RequestId::new("request-1").unwrap();
    assert_eq!(
        room.access.end(&page, PageEnd::Finished),
        Err(SaveUncertain)
    );
}
