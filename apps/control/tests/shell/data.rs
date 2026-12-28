//! The data endpoint, without a socket: whole requests in, whole answers out.

use crate::stage::{Classroom, DOORMAN, FORM, JSON, MESSAGE, classroom};
use control::shell::data::{KEY_HEADER, MACHINE_HEADER};
use http::{HeaderValue, Method, Request, Response};
use serde_json::{Value, json};
use yours_access::{PageEnd, SaveUncertain};
use yours_core::formats::class_app_v1::Read;
use yours_core::ids::RequestId;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::serves::World;
use yours_core::text::Text;
use yours_testkit::build::{extra, person, row, school_time};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;

const STEP: &str = "/v1/extras/family-steps/assignment-5.step-1";

/// The one answer to everything that is refused.
pub fn assert_refused(answer: &Response<Vec<u8>>, what: &str) {
    assert_eq!(answer.status(), 403, "{what}");
    assert_eq!(answer.body(), b"{\"error\":\"refused\"}", "{what}");
    assert_eq!(answer.headers()["content-type"], "application/json");
    assert_eq!(answer.headers()["cache-control"], "no-store");
    // Nothing else may tell one refusal from another.
    let others = ["content-type", "cache-control", "content-length"];
    let told = answer
        .headers()
        .keys()
        .all(|name| others.contains(&name.as_str()));
    assert!(told, "{what}: {:?}", answer.headers());
}

pub fn body(answer: &Response<Vec<u8>>) -> Value {
    assert_eq!(answer.headers()["content-type"], JSON);
    serde_json::from_slice(answer.body()).unwrap()
}

/// The body or the fields of an example in `contracts/class-app-v1`.
fn example(name: &str) -> Value {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../contracts/class-app-v1/examples"
    );
    let text = std::fs::read(format!("{folder}/{name}.json")).unwrap();
    serde_json::from_slice::<Value>(&text).unwrap()["body"].take()
}

fn fields(value: &Value) -> Vec<&String> {
    value.as_object().unwrap().keys().collect()
}

fn messages(room: &Classroom) -> usize {
    let read = Read::Messages { about_pupil: None };
    let seen = run(room.live.read(&room.visitor.arrive(), &read, school_time())).unwrap();
    seen["items"].as_array().unwrap().len()
}

#[test]
fn every_read_gives_what_the_store_says() {
    let pupil = Some(person("pupil-1"));
    let cases = [
        ("/v1/me", Read::Me),
        ("/v1/assignments", Read::Assignments { class: None }),
        (
            "/v1/assignments?class=class-7a",
            Read::Assignments {
                class: Some("class-7a".to_owned().try_into().unwrap()),
            },
        ),
        (
            "/v1/submissions",
            Read::Submissions {
                assignment: None,
                pupil: None,
            },
        ),
        (
            "/v1/submissions?pupil=pupil-1&assignment=2",
            Read::Submissions {
                assignment: Some(row(2)),
                pupil: pupil.clone(),
            },
        ),
        ("/v1/messages", Read::Messages { about_pupil: None }),
        (
            "/v1/messages?about_pupil=pupil-1",
            Read::Messages { about_pupil: pupil },
        ),
        (
            STEP,
            Read::Extra(extra("family-steps", "assignment-5.step-1")),
        ),
        (
            "/v1/extras/family-steps/other",
            Read::Extra(extra("family-steps", "other")),
        ),
    ];
    // The teacher of two classes sees more than a filter leaves, so a lost filter shows.
    for who in ["pupil-1", "teacher-1"] {
        let room = classroom(who);
        for (target, read) in &cases {
            let answer = room.send(room.read(target));
            assert_eq!(answer.status(), 200, "{who} {target}");
            let stored = run(room.live.read(&room.visitor.arrive(), read, school_time()));
            assert_eq!(body(&answer), stored.unwrap(), "{who} {target}");
        }
    }
}

#[test]
fn every_create_answers_201_and_a_repeat_gets_the_same_answer() {
    let cases = [
        ("teacher-1", "assignments", "valid-assignments-create"),
        ("pupil-1", "submissions", "valid-submissions-create"),
        ("pupil-1", "messages", "valid-messages-create"),
    ];
    for (who, what, name) in cases {
        let room = classroom(who);
        let target = format!("/v1/{what}");
        let sent = example(name);
        let first = room.send(room.save(Method::POST, &target, &sent.to_string()));
        assert_eq!(first.status(), 201, "{what}");
        let saved = body(&first);
        let shape = example(&format!("{name}-response"));
        assert_eq!(fields(&saved), fields(&shape), "{what}");
        for (field, value) in sent.as_object().unwrap() {
            assert_eq!(saved[field], *value, "{what}");
        }
        let again = room.send(room.save(Method::POST, &target, &sent.to_string()));
        assert_eq!((again.status(), body(&again)), (first.status(), saved));
    }
}

#[test]
fn small_records_are_put_and_deleted() {
    let room = classroom("pupil-1");
    let put = room.save(Method::PUT, STEP, r#"{"value":{"done":[1,null]}}"#);
    let answer = room.send(put);
    assert_eq!(answer.status(), 200);
    assert_eq!(body(&answer), json!({"value": {"done": [1, null]}}));

    let mut delete = room.save(Method::DELETE, STEP, "");
    delete
        .headers_mut()
        .insert("x-app-step", "2".parse().unwrap());
    let answer = room.send(delete);
    assert_eq!(answer.status(), 204);
    assert!(answer.body().is_empty());
    let record = extra("family-steps", "assignment-5.step-1");
    let stored = run(room.live.record(&World::Live, &person("pupil-1"), &record));
    assert_eq!(stored, Ok(None));
}

/// The number of the step reaches the store: another number is another save.
#[test]
fn two_steps_are_two_saves() {
    let room = classroom("pupil-1");
    let before = messages(&room);
    for step in ["1", "2", "1000"] {
        let mut save = room.save(Method::POST, "/v1/messages", MESSAGE);
        save.headers_mut()
            .insert("x-app-step", step.parse().unwrap());
        assert_eq!(room.send(save).status(), 201);
    }
    assert_eq!(messages(&room), before + 3);
}

type Change = fn(&mut Request<Vec<u8>>);

/// Sends a good message with one thing changed: refused, and nothing is saved. Without the change
/// it is saved.
fn refuses_saves(cases: &[(&str, Change)]) {
    let room = classroom("pupil-1");
    let before = messages(&room);
    for (what, change) in cases {
        let mut save = room.save(Method::POST, "/v1/messages", MESSAGE);
        change(&mut save);
        assert_refused(&room.send(save), what);
        assert_eq!(messages(&room), before, "{what}");
    }
    let good = room.send(room.save(Method::POST, "/v1/messages", MESSAGE));
    assert_eq!(good.status(), 201);
}

fn set(request: &mut Request<Vec<u8>>, name: &'static str, value: &str) {
    let value = HeaderValue::from_bytes(value.as_bytes()).unwrap();
    request.headers_mut().insert(name, value);
}

fn add(request: &mut Request<Vec<u8>>, name: &'static str, value: &str) {
    let value = HeaderValue::from_bytes(value.as_bytes()).unwrap();
    request.headers_mut().append(name, value);
}

/// Somebody else than the doorman: the rest of the request is right, also the machine's name.
#[test]
fn only_the_doorman_is_answered() {
    refuses_saves(&[
        ("no key", |r| {
            r.headers_mut().remove(KEY_HEADER);
        }),
        ("an empty key", |r| set(r, KEY_HEADER, "")),
        ("another key", |r| {
            set(r, KEY_HEADER, "synthetic-doorman-key-for-tests-0002");
        }),
        ("the start of the key", |r| {
            set(r, KEY_HEADER, &DOORMAN[..DOORMAN.len() - 1]);
        }),
        ("more than the key", |r| {
            set(r, KEY_HEADER, &format!("{DOORMAN}1"));
        }),
        ("the key twice", |r| add(r, KEY_HEADER, DOORMAN)),
        ("a wrong key after the right one", |r| {
            add(r, KEY_HEADER, "wrong");
        }),
        ("the key in the address", |r| {
            r.headers_mut().remove(KEY_HEADER);
            *r.uri_mut() = format!("/v1/messages?{KEY_HEADER}={DOORMAN}")
                .parse()
                .unwrap();
        }),
    ]);
}

#[test]
fn a_machine_is_named_exactly_once() {
    refuses_saves(&[
        ("no machine", |r| {
            r.headers_mut().remove(MACHINE_HEADER);
        }),
        ("another machine", |r| set(r, MACHINE_HEADER, "machine-2")),
        ("no machine ID", |r| set(r, MACHINE_HEADER, "Machine 1")),
        ("the machine twice", |r| add(r, MACHINE_HEADER, "machine-1")),
        ("a second machine", |r| add(r, MACHINE_HEADER, "machine-2")),
    ]);
}

#[test]
fn the_headers_of_a_save_are_strict() {
    refuses_saves(&[
        ("no pass", |r| {
            r.headers_mut().remove("x-app-pass");
        }),
        ("another pass", |r| set(r, "x-app-pass", "v1.e30.AAAA")),
        ("the pass twice", |r| {
            let pass = r.headers()["x-app-pass"].clone();
            r.headers_mut().append("x-app-pass", pass);
        }),
        ("no step", |r| {
            r.headers_mut().remove("x-app-step");
        }),
        ("step 0", |r| set(r, "x-app-step", "0")),
        ("step 1001", |r| set(r, "x-app-step", "1001")),
        ("step 01", |r| set(r, "x-app-step", "01")),
        ("step +1", |r| set(r, "x-app-step", "+1")),
        ("the step twice", |r| add(r, "x-app-step", "1")),
        ("no form", |r| {
            r.headers_mut().remove("x-app-form-id");
        }),
        ("a short form ID", |r| {
            set(r, "x-app-form-id", &FORM[..31]);
        }),
        ("the form of another page", |r| {
            set(r, "x-app-form-id", &"c".repeat(32));
        }),
        ("a form ID in capitals", |r| {
            set(r, "x-app-form-id", &FORM.to_uppercase());
        }),
        ("the form twice", |r| add(r, "x-app-form-id", FORM)),
        ("no content type", |r| {
            r.headers_mut().remove("content-type");
        }),
        ("a form as content", |r| {
            set(r, "content-type", "application/x-www-form-urlencoded");
        }),
    ]);
}

#[test]
fn the_body_of_a_save_is_strict() {
    fn body(request: &mut Request<Vec<u8>>, body: &[u8]) {
        *request.body_mut() = body.to_vec();
    }
    refuses_saves(&[
        ("no body", |r| body(r, b"")),
        ("no JSON", |r| body(r, b"to=teacher-1")),
        ("a list", |r| body(r, b"[]")),
        ("more after the end", |r| {
            r.body_mut().extend_from_slice(b"{}");
        }),
        ("not UTF-8", |r| {
            body(
                r,
                b"{\"to\":\"teacher-1\",\"about_pupil\":\"pupil-1\",\"text\":\"\xff\"}",
            );
        }),
        ("a field too few", |r| {
            body(r, br#"{"to":"teacher-1","about_pupil":"pupil-1"}"#);
        }),
        // The person comes from the pass.
        ("a sender", |r| {
            let more = MESSAGE.replace('{', r#"{"from":"pupil-2","#);
            body(r, more.as_bytes());
        }),
        ("a field twice", |r| {
            let more = MESSAGE.replace('{', r#"{"to":"teacher-1","#);
            body(r, more.as_bytes());
        }),
    ]);
}

#[test]
fn addresses_and_methods_that_the_contract_does_not_have_are_refused() {
    let room = classroom("teacher-1");
    let targets = [
        "/",
        "/health",
        "/v1",
        "/v1/",
        "/v1/me/",
        "//v1/me",
        "/V1/me",
        "/v1/people",
        "/v2/me",
        "/v1/me?all=1",
        "/v1/me?",
        "/v1/assignments?pupil=pupil-1",
        "/v1/assignments?class=class-7a&class=class-7b",
        "/v1/assignments?class=",
        "/v1/assignments?class=Class",
        "/v1/submissions?assignment=02",
        "/v1/submissions?assignment=%2B2",
        "/v1/submissions?assignment=-2",
        "/v1/submissions?assignment=0",
        "/v1/submissions?assignment=two",
        "/v1extras/family-steps/assignment-5.step-1",
        "/v1//extras/family-steps/assignment-5.step-1",
        "/v1/extras/family-steps",
        "/v1/extras/family-steps/",
        "/v1/extras/family-steps/a/b",
        "/v1/extras/family-steps/.a",
        "/v1/extras/Family/a",
        "/v1/extras/another-family/a",
        "/v1/extras/family-steps/a?b=1",
    ];
    for target in targets {
        assert_refused(&room.send(room.read(target)), target);
    }
    for (method, target) in [
        (Method::HEAD, "/v1/me"),
        (Method::OPTIONS, "/v1/me"),
        (Method::POST, "/v1/me"),
        (Method::DELETE, "/v1/messages"),
        (Method::PATCH, STEP),
        (Method::POST, STEP),
    ] {
        let mut request = room.save(method.clone(), target, "");
        assert_refused(&room.send(request.clone()), &format!("{method} {target}"));
        request.headers_mut().remove("x-app-step");
        request.headers_mut().remove("x-app-form-id");
        assert_refused(&room.send(request), &format!("{method} {target}"));
    }
    assert_eq!(room.send(room.read("/v1/me")).status(), 200);
}

#[test]
fn a_read_has_no_body_and_no_save_headers_and_a_delete_no_body() {
    let room = classroom("pupil-1");
    let mut with_body = room.read("/v1/me");
    *with_body.body_mut() = b"{}".to_vec();
    assert_refused(&room.send(with_body), "a read with a body");
    for (name, value) in [("x-app-step", "1"), ("x-app-form-id", FORM)] {
        let mut read = room.read("/v1/me");
        set(&mut read, name, value);
        assert_refused(&room.send(read), name);
    }
    let delete = room.save(Method::DELETE, STEP, r#"{"value":1}"#);
    assert_refused(&room.send(delete), "a delete with a body");
    let kept = room.send(room.read(STEP));
    assert_eq!(body(&kept)["found"], true);
}

/// The guest gets the same refusal for all of these. Only the log knows more.
#[test]
fn what_access_or_the_store_refuses_is_the_same_refusal() {
    let room = classroom("pupil-1");
    let save = || room.save(Method::POST, "/v1/messages", MESSAGE);
    let mut to_a_stranger = save();
    *to_a_stranger.body_mut() = MESSAGE.replace("teacher-1", "teacher-2").into();
    assert_refused(&room.send(to_a_stranger), "the app's rule");

    room.live.faults.next(LiveCall::Save, LiveFault::Fails);
    assert_refused(&room.send(save()), "a store that failed");
    room.live.faults.next(LiveCall::Read, LiveFault::Lost);
    assert_refused(&room.send(room.read("/v1/me")), "a read without an answer");
    run(room.live.close_gate(&World::Live)).unwrap();
    assert_refused(&room.send(save()), "the gate is closed");
    run(room.live.open_gate(&World::Live)).unwrap();

    assert_eq!(room.send(save()).status(), 201);
    let mut other = save();
    *other.body_mut() = MESSAGE.replace("question", "answer").into();
    assert_refused(&room.send(other), "a repeat with other content");
}

/// The machine hears "refused" as always. The router learns the truth from `Access::end`.
#[test]
fn a_save_without_an_answer_is_told_to_the_router_and_not_to_the_machine() {
    for fault in [LiveFault::Lost, LiveFault::LostButDone] {
        let room = classroom("pupil-1");
        room.live.faults.next(LiveCall::Save, fault);
        let answer = room.send(room.save(Method::POST, "/v1/messages", MESSAGE));
        assert_refused(&answer, "a save without an answer");
        assert_eq!(room.live.faults.left(), 0);
        let page = RequestId::new("request-1").unwrap();
        let end = room.access.end(&page, PageEnd::Finished);
        assert_eq!(end, Err(SaveUncertain));
    }
}

#[test]
fn an_answer_over_five_mebibytes_is_refused_and_not_cut() {
    let room = classroom("teacher-1");
    let fill = |rows: u64| {
        let change = |school: &mut yours_testkit::school::School| {
            let mut one = school.submissions[0].clone();
            one.work = Text::new("x".repeat(16_384)).unwrap();
            school.submissions = (1..=rows)
                .map(|id| {
                    one.id = row(id);
                    one.clone()
                })
                .collect();
        };
        room.live.change_school(&World::Live, change).unwrap();
        room.send(room.read("/v1/submissions"))
    };
    // 300 and 330 times 16 KiB: just under and over the limit.
    let under = fill(300);
    assert_eq!(under.status(), 200);
    assert_eq!(body(&under)["items"].as_array().unwrap().len(), 300);
    assert_refused(&fill(330), "too large");
}
