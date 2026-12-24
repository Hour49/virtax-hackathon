//! Playing: what is sent, in which order, and what a step that went well leaves.

use crate::site::*;
use serde_json::json;
use yours_core::ports::guest::DialError;
use yours_updates::compare::{NoPage, RunState};

/// A person who opens two pages at once is no journey, and a world that runs ahead could not take over an
/// address of the others.
#[test]
fn a_step_begins_when_all_worlds_are_done_with_the_one_before() {
    let stage = stage(json!([{"open": "/1"}, {"open": "/2"}, {"open": "/3"}]));
    for step in 1..=3 {
        stage.all(&format!("GET /{step}"), redirect(303, &format!("/{step}b")));
        stage.all(&format!("GET /{step}b"), html("here"));
    }
    let input = stage.records();
    let seen = stage.seen();
    assert_eq!(seen.len(), 30);
    for (number, of_step) in (1..).zip(seen.chunks(10)) {
        let expected = [format!("GET /{number}"), format!("GET /{number}b")];
        for (world, name) in NAMES.iter().enumerate() {
            let its = of_step.iter().filter(|seen| seen.world == world);
            let its: Vec<_> = its.map(|seen| seen.what.clone()).collect();
            assert_eq!(its, expected, "{name}");
        }
    }
    for run in five(&input) {
        assert_eq!(run.state, RunState::Complete);
        assert!(run.steps.values().all(|step| step.possible));
        assert_eq!(step(run, 2).address, "/2b");
    }
}

/// Steps are counted through all scenes, and what the check expects is no step.
#[test]
fn the_check_is_played_without_what_it_expects() {
    let mut stage = stage(json!([{"open": "/"}]));
    stage.check = check(&[
        (
            "pupil-1",
            json!([{"open": "/"}, {"expect_status": 200}, {"open": "/steps"}]),
        ),
        ("teacher-1", json!([{"open": "/"}])),
    ]);
    stage.all("GET /", html("home"));
    stage.all("GET /steps", html("steps"));
    let input = stage.records();
    let expected = [
        key("check", 1, "pupil-1"),
        key("check", 2, "pupil-1"),
        key("check", 3, "teacher-1"),
    ];
    assert_eq!(input.steps, expected.into());
    for (world, run) in five(&input).into_iter().enumerate() {
        assert!(run.steps.keys().eq(&input.steps));
        let seen = stage.seen().into_iter().filter(|seen| seen.world == world);
        let people: Vec<_> = seen.map(|seen| (seen.person, seen.what)).collect();
        let expected = [
            ("pupil-1", "GET /"),
            ("pupil-1", "GET /steps"),
            ("teacher-1", "GET /"),
        ];
        assert_eq!(
            people,
            expected.map(|(who, what)| (who.to_owned(), what.to_owned()))
        );
    }
}

/// The addresses, the names of the fields and the form IDs differ, and what a person does is the same.
#[test]
fn each_world_goes_by_its_own_page() {
    let stage = stage(json!([
        {"open": "/"},
        {"follow": {"link": "Steps"}},
        {"submit": {"form": {"heading": "My steps"}, "fields": [{"label": "Note", "value": "Räume & Zeit"}]}},
    ]));
    for world in 0..5 {
        stage.at(
            world,
            "GET /",
            html(&format!("<a href=\"steps{world}?of=me\">Steps</a>")),
        );
        let form = format!(
            "<h1>My steps</h1><form method=\"post\" action=\"?save={world}\">\
             <input type=\"hidden\" name=\"_form_id\" value=\"form-{world}\">\
             <label>Note <input name=\"note{world}\"></label><button>Save</button></form>"
        );
        stage.at(world, &format!("GET /steps{world}?of=me"), html(&form));
        stage.at(
            world,
            &format!("POST /steps{world}?save={world}"),
            html(&format!("saved in {world}")),
        );
    }
    let input = stage.records();
    for (world, run) in five(&input).into_iter().enumerate() {
        let last = step(run, 3);
        assert!(last.possible);
        assert_eq!(last.address, format!("/steps{world}?save={world}"));
        assert!(text(last).contains(&format!("saved in {world}")));
        let mut seen = stage.seen().into_iter();
        let sent = seen.rfind(|seen| seen.world == world).unwrap();
        let body = format!("_form_id=form-{world}&note{world}=R%C3%A4ume");
        assert!(sent.body.starts_with(&body), "{}", sent.body);
        let encoding = (
            "content-type".to_owned(),
            "application/x-www-form-urlencoded".to_owned(),
        );
        assert_eq!(sent.headers, [encoding]);
    }
}

/// The page is the last one, and everything that the version did on the way counts.
#[test]
fn a_step_has_the_operations_of_all_its_requests() {
    let stage = stage(json!([
        {"open": "/"},
        {"submit": {"form": {"label": "Save"}, "fields": []}},
        {"open": "/after"},
    ]));
    let form = "<form method=\"post\" action=\"/save\"><button>Save</button></form>";
    stage.all("GET /", html(form).with(&["me.get"]));
    let saved = redirect(303, "/saved?id=7").with(&["extras.put", "extras.refused"]);
    stage.all("POST /save", saved);
    let shown = with_status(404, "saved").with(&["extras.list", "extras.list"]);
    stage.all("GET /saved?id=7", shown);
    stage.all("GET /after", html(""));
    let input = stage.records();
    for run in five(&input) {
        assert_eq!(operations(step(run, 1)), ["me.get"]);
        let saved = step(run, 2);
        let all = ["extras.put", "extras.refused", "extras.list", "extras.list"];
        assert_eq!(operations(saved), all);
        assert!(!saved.operations[1].allowed);
        assert_eq!(saved.address, "/saved?id=7");
        let page = saved.page.as_ref().unwrap();
        assert_eq!(page.status, 404);
        let kind = (
            "content-type".to_owned(),
            "text/html; charset=utf-8".to_owned(),
        );
        assert_eq!(page.headers, [kind]);
        assert!(text(saved).contains("saved"));
        assert_eq!(operations(step(run, 3)), [""; 0]);
    }
}

/// As the check runner does it.
#[test]
fn which_redirects_are_followed() {
    let form = "<form method=\"post\" action=\"/0\"><button>Go</button></form>";
    let submit = json!({"submit": {"form": {"label": "Go"}, "fields": []}});
    let open = json!({"open": "/0"});
    for (action, status, length, is_shown) in [
        (&open, 301, 5, true),
        (&open, 302, 1, true),
        (&open, 307, 5, true),
        (&open, 308, 1, true),
        (&open, 303, 6, false),
        (&submit, 303, 5, true),
        (&submit, 303, 6, false),
        (&submit, 301, 1, true),
        (&submit, 302, 1, true),
        (&submit, 307, 1, false),
        (&submit, 308, 1, false),
    ] {
        let stage = stage(json!([{"open": "/"}, action, {"open": "/"}]));
        stage.all("GET /", html(form));
        for number in 0..length {
            let method = if number == 0 && *action == submit {
                "POST"
            } else {
                "GET"
            };
            // Only the first answer to a form can ask for the form again.
            let status = if number == 0 { status } else { 307 };
            stage.all(
                &format!("{method} /{number}"),
                redirect(status, &format!("/{}", number + 1)),
            );
        }
        stage.all(&format!("GET /{length}"), html("the end"));
        let input = stage.records();
        let what = format!("{action} {status} {length}");
        for run in five(&input) {
            let its = step(run, 2);
            assert_eq!(its.page.is_ok(), is_shown, "{what}");
            if is_shown {
                assert_eq!(its.address, format!("/{length}"), "{what}");
            } else {
                assert_eq!(no_page(its), Some(NoPage::NotShown), "{what}");
            }
            assert!(its.possible, "{what}");
            assert!(step(run, 3).page.is_ok(), "{what}");
        }
        let posts = stage
            .asked(B_PLUS)
            .into_iter()
            .filter(|what| what.starts_with("POST"));
        assert_eq!(
            posts.count(),
            usize::from(*action == submit),
            "{what}: a form goes out once"
        );
    }
}

/// The address is where the silent request went, and what the ones before it did is known.
#[test]
fn a_redirect_that_ends_badly_keeps_what_was_done_before() {
    let no_answer = DialError::NoAnswer {
        why: "it hung up".to_owned(),
    };
    let not_shown = || redirect(303, "https://elsewhere.test/").with(&["extras.put"]);
    for (end, outcome, done) in [
        (fails(no_answer), NoPage::NoAnswer, vec!["me.get"]),
        // The router refuses such an address itself. If it did not, nobody would follow it.
        (not_shown(), NoPage::NotShown, vec!["me.get", "extras.put"]),
    ] {
        let stage = stage(json!([{"open": "/"}]));
        stage.all("GET /", redirect(303, "/next?to=1").with(&["me.get"]));
        stage.all("GET /next?to=1", end);
        for run in five(&stage.records()) {
            let its = step(run, 1);
            assert_eq!(no_page(its), Some(outcome));
            assert_eq!(its.address, "/next?to=1");
            assert_eq!(operations(its), done);
        }
    }
}

/// Another person, or the same one later: nobody goes on from a page of the scene before.
#[test]
fn a_scene_begins_with_a_page_of_its_own() {
    let mut stage = stage(json!([]));
    let follow = json!([{"open": "/b"}, {"follow": {"link": "On"}}]);
    stage.check = check(&[("pupil-1", json!([{"open": "/a"}])), ("pupil-2", follow)]);
    stage.all("GET /a", html("<a href=\"/wrong\">On</a>"));
    stage.all("GET /b", html("<a href=\"/right\">On</a>"));
    stage.all("GET /right", html(""));
    let input = stage.records();
    for run in five(&input) {
        assert_eq!(run.steps[&key("check", 3, "pupil-2")].address, "/right");
    }
    assert!(
        stage.seen()[5..]
            .iter()
            .all(|seen| seen.person == "pupil-2")
    );
}
