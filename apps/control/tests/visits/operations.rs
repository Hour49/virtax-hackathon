//! What the list of operations holds.

use crate::stage::{ANA, BEN, Call, FAMILY, Stage, get, moves_to_steps, play, post, settle};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use yours_core::formats::release::OperationKind;
use yours_core::ids::Hash;
use yours_core::ports::guest::DialError;
use yours_core::ports::versions::{DataOperation, Observations, VisitError};
use yours_core::serves::World;
use yours_testkit::build::person;

/// Name, whose data and whether it was allowed.
fn short(operations: &[DataOperation]) -> Vec<(&str, bool)> {
    let short = operations.iter();
    short
        .map(|one| (one.operation.as_str(), one.allowed))
        .collect()
}

/// Name, kind, whose, which classes, and a hash for each field.
type Whole = (
    String,
    OperationKind,
    Vec<String>,
    Vec<String>,
    BTreeMap<String, Hash>,
);

fn expected(name: &str, kind: OperationKind, about: &[&str], fields: Value) -> Whole {
    let about = about.iter().map(ToString::to_string).collect();
    let hash = |value: &Value| Hash::of(value.to_string().as_bytes());
    let content = fields.as_object().unwrap().iter();
    let content = content.map(|(name, value)| (name.clone(), hash(value)));
    // Only what the request itself says.
    let class = fields.get("class").and_then(Value::as_str);
    let classes = class.map(str::to_owned).into_iter().collect();
    (name.to_owned(), kind, about, classes, content.collect())
}

fn whole(one: &DataOperation) -> Whole {
    assert_eq!(one.contract.as_str(), "class-app-v1");
    (
        one.operation.to_string(),
        one.kind,
        one.about.iter().map(ToString::to_string).collect(),
        one.classes.iter().map(ToString::to_string).collect(),
        one.content
            .iter()
            .map(|(name, hash)| (name.to_string(), hash.clone()))
            .collect(),
    )
}

#[test]
fn every_read_says_what_it_was_whose_and_with_which_filters() {
    play(async {
        let stage = Stage::new().await;
        stage.on("/", async |call: Call| {
            for path in [
                "/v1/me",
                "/v1/assignments",
                "/v1/assignments?class=class-7a",
                "/v1/submissions",
                "/v1/submissions?pupil=pupil-2&assignment=3",
                "/v1/messages",
                "/v1/messages?about_pupil=pupil-1",
                "/v1/extras/family-steps/a",
            ] {
                call.get(path).await;
            }
            call.page("home")
        });
        let seen = stage.visit(ANA, get("/")).await.unwrap().operations;
        assert!(seen.iter().all(|one| one.allowed), "{seen:?}");
        let read =
            |name, about: &[&str], fields| expected(name, OperationKind::Read, about, fields);
        let right = [
            read("me.get", &[ANA], json!({})),
            read("assignments.list", &[], json!({})),
            read("assignments.list", &[], json!({ "class": "class-7a" })),
            read("submissions.list", &[ANA], json!({})),
            read(
                "submissions.list",
                &[BEN],
                json!({ "pupil": BEN, "assignment": 3 }),
            ),
            read("messages.list", &[ANA], json!({})),
            read("messages.list", &[ANA], json!({ "about_pupil": ANA })),
            read(
                "extras.get",
                &[ANA],
                json!({ "family": FAMILY, "key": "a" }),
            ),
        ];
        assert_eq!(seen.iter().map(whole).collect::<Vec<_>>(), right);
    });
}

/// An update takes the tasks of one class for a part of all tasks, also if the pupil isn't in that class
/// (`crates/updates/tests/compare/README.md`). That is right only because nothing comes back for them.
#[test]
fn a_pupil_can_ask_for_the_tasks_of_another_class_and_gets_nothing() {
    play(async {
        let stage = Stage::new().await;
        let in_the_class = "pupil-5";
        let world = World::Test(stage.world.clone());
        moves_to_steps(&stage.live, &world, in_the_class).await;
        // This page shows everything that it gets.
        stage.on("/", async |call: Call| {
            let (status, tasks) = call.get("/v1/assignments?class=class-7b").await;
            call.page(&format!("{status} {tasks}"))
        });
        let mut pages = Vec::new();
        for who in [ANA, in_the_class] {
            let seen = stage.visit(who, get("/")).await.unwrap();
            let class = json!({ "class": "class-7b" });
            let question = expected("assignments.list", OperationKind::Read, &[], class);
            let asked: Vec<_> = seen.operations.iter().map(whole).collect();
            assert_eq!(asked, [question], "{who}");
            assert_eq!(short(&seen.operations), [("assignments.list", true)]);
            pages.push(String::from_utf8(seen.page.body).unwrap());
        }
        assert_eq!(pages[0], r#"200 {"items":[]}"#);
        // The same question gives something to whoever is in the class.
        for title in ["Count the garden birds", "Plan next week's walk"] {
            assert!(pages[1].contains(title), "{}", pages[1]);
        }
    });
}

#[test]
fn every_save_says_what_was_saved() {
    play(async {
        let stage = Stage::new().await;
        let submission = json!({ "assignment": 5, "work": "my work" });
        let message = json!({ "to": "teacher-1", "about_pupil": ANA, "text": "hello" });
        let assignment = json!({
            "class": "class-7a", "title": "t", "instructions": "i",
            "deadline": "2026-12-30T12:00:00Z",
        });
        let bodies = [submission.clone(), message.clone(), assignment.clone()];
        stage.on("/save", move |call: Call| {
            let bodies = bodies.clone();
            async move {
                let paths = ["/v1/submissions", "/v1/messages", "/v1/assignments"];
                for (path, body) in paths.into_iter().zip(bodies) {
                    let request = http::Request::post(path);
                    call.ask(Some(&call.pass()), request, Some(body)).await;
                }
                call.put("b", json!([1, 2])).await;
                let delete = http::Request::delete("/v1/extras/family-steps/b");
                let delete = delete.header("x-app-step", "2");
                let delete = delete.header("x-app-form-id", call.form());
                call.ask(Some(&call.pass()), delete, None).await;
                call.page("saved")
            }
        });
        let form = stage.form(ANA).await;
        let request = post("/save", &format!("_form_id={form}"));
        let seen = stage.visit(ANA, request).await.unwrap().operations;
        let write =
            |name, about: &[&str], fields| expected(name, OperationKind::Write, about, fields);
        let right = [
            write("submissions.create", &[ANA], submission),
            write("messages.create", &[ANA], message),
            write("assignments.create", &[], assignment),
            write(
                "extras.put",
                &[ANA],
                json!({ "family": FAMILY, "key": "b", "value": [1, 2] }),
            ),
            write(
                "extras.delete",
                &[ANA],
                json!({ "family": FAMILY, "key": "b" }),
            ),
        ];
        assert_eq!(seen.iter().map(whole).collect::<Vec<_>>(), right);
    });
}

/// The page says nothing about it, and the list does.
#[test]
fn what_was_refused_is_in_the_list_too() {
    play(async {
        let stage = Stage::new().await;
        stage.on("/", async |call: Call| {
            assert_eq!(call.get("/v1/me").await.0, 200);
            assert_eq!(call.get("/v1/extras/another/a").await.0, 403);
            // A page that is only opened may not save.
            assert_eq!(call.put("a", json!(1)).await, 403);
            call.page("all is fine")
        });
        let seen = stage.visit(ANA, get("/")).await.unwrap().operations;
        let right = [
            ("me.get", true),
            ("extras.get", false),
            ("extras.put", false),
        ];
        assert_eq!(short(&seen), right);
        assert_eq!(stage.record(ANA, "a").await, Ok(None));
    });
}

/// The first one is held back in the database until the second one is over.
#[test]
fn the_order_is_the_one_in_which_they_arrived() {
    play(async {
        let stage = Stage::new().await;
        stage.slow.holds.store(true, Ordering::SeqCst);
        let slow = stage.slow.clone();
        stage.on("/", move |call: Call| {
            let slow = slow.clone();
            async move {
                let second = async {
                    settle().await;
                    call.get("/v1/me").await;
                    slow.go.notify_one();
                };
                tokio::join!(call.get("/v1/assignments"), second);
                call.page("home")
            }
        });
        let seen = stage.visit(ANA, get("/")).await.unwrap().operations;
        assert_eq!(short(&seen), [("assignments.list", true), ("me.get", true)]);
    });
}

/// The app hangs up before the answer, or never waits for it. It got nothing, and it did ask.
#[test]
fn what_the_app_does_not_wait_for_is_in_the_list_too() {
    play(async {
        let stage = Stage::new().await;
        stage.slow.holds.store(true, Ordering::SeqCst);
        stage.on("/", async |call: Call| {
            let hangs_up = tokio::time::timeout(
                std::time::Duration::from_millis(5),
                call.get("/v1/assignments"),
            );
            hangs_up.await.unwrap_err();
            let later = call.clone();
            tokio::spawn(async move { later.get("/v1/assignments?class=class-7a").await });
            settle().await;
            call.get("/v1/me").await;
            call.page("home")
        });
        let seen = stage.visit(ANA, get("/")).await.unwrap().operations;
        let names: Vec<_> = short(&seen).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["assignments.list", "assignments.list", "me.get"]);
    });
}

/// Ana's page is open while Ben's whole visit runs, in the same machine or in one of another world.
#[test]
fn two_visits_at_the_same_time_have_a_list_each() {
    for same_machine in [true, false] {
        play(async {
            let stage = Stage::new().await;
            let (opened, go) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
            let (begins, waits) = (opened.clone(), go.clone());
            stage.on("/ana", move |call: Call| {
                let (begins, waits) = (begins.clone(), waits.clone());
                async move {
                    call.get("/v1/me").await;
                    begins.notify_one();
                    waits.notified().await;
                    call.get("/v1/messages").await;
                    call.page("ana")
                }
            });
            stage.on("/ben", async |call: Call| {
                call.get("/v1/submissions").await;
                call.get("/v1/submissions").await;
                call.page("ben")
            });
            let (visits, app) = (stage.visits.clone(), stage.app.clone());
            let ana =
                tokio::spawn(async move { visits.visit(&app, &person(ANA), &get("/ana")).await });
            tokio::select! {
                () = opened.notified() => {}
                () = tokio::time::sleep(std::time::Duration::from_secs(60)) => {
                    panic!("Ana's page never opened")
                }
            }
            let machine = if same_machine {
                &stage.app
            } else {
                &stage.other_app
            };
            let ben = stage
                .visits
                .visit(machine, &person(BEN), &get("/ben"))
                .await;
            go.notify_one();
            let (ana, ben) = (ana.await.unwrap().unwrap(), ben.unwrap());
            assert_eq!(
                short(&ana.operations),
                [("me.get", true), ("messages.list", true)]
            );
            let submissions = ("submissions.list", true);
            assert_eq!(short(&ben.operations), [submissions, submissions]);
            assert_eq!(ben.operations[0].about, [person(BEN)]);
        });
    }
}

/// Two versions work together: Ben's machine has the pass of Ana's open page.
#[test]
fn another_machine_puts_nothing_into_the_list() {
    play(async {
        let stage = Stage::new().await;
        let ana_pass = Arc::new(Mutex::new(String::new()));
        let (opened, go) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        let (says, begins, waits) = (ana_pass.clone(), opened.clone(), go.clone());
        stage.on("/ana", move |call: Call| {
            *says.lock().unwrap() = call.pass();
            let (begins, waits) = (begins.clone(), waits.clone());
            async move {
                begins.notify_one();
                waits.notified().await;
                call.get("/v1/me").await;
                call.page("ana")
            }
        });
        stage.on("/ben", move |call: Call| {
            let pass = ana_pass.lock().unwrap().clone();
            async move {
                assert_eq!(call.get_with(Some(&pass), "/v1/messages").await.0, 403);
                assert_eq!(call.get_with(None, "/v1/messages").await.0, 403);
                call.page("ben")
            }
        });
        let (visits, app) = (stage.visits.clone(), stage.app.clone());
        let ana = tokio::spawn(async move { visits.visit(&app, &person(ANA), &get("/ana")).await });
        let limit = std::time::Duration::from_secs(60);
        let begun = tokio::time::timeout(limit, opened.notified()).await;
        begun.expect("Ana's page never opened");
        let (machine, ben) = (&stage.other_app, person(BEN));
        let ben = stage.visits.visit(machine, &ben, &get("/ben")).await;
        go.notify_one();
        assert_eq!(short(&ben.unwrap().operations), []);
        let ana = ana.await.unwrap().unwrap();
        assert_eq!(short(&ana.operations), [("me.get", true)]);
    });
}

/// An app that never stops asking would fill our memory.
#[test]
fn more_than_a_thousand_operations_are_too_many() {
    for (count, is_fine) in [(1000, true), (1001, false)] {
        play(async {
            let stage = Stage::new().await;
            stage.on("/", move |call: Call| async move {
                for _ in 0..count {
                    call.get("/v1/me").await;
                }
                call.page("home")
            });
            let seen = stage.visit(ANA, get("/")).await;
            if is_fine {
                assert_eq!(seen.unwrap().operations.len(), count);
            } else {
                assert_eq!(seen, Err(VisitError::Dial(DialError::TooLarge)));
            }
        });
    }
}
