//! Forms, headers and redirects, by the rules of the router (`tests/router/forms.rs`).

use crate::stage::{ANA, BEN, Call, PASS_KEY, Stage, get, now, page, play, post};
use serde_json::json;
use yours_access::verify;
use yours_core::ports::versions::{Observations, VisitError};
use yours_core::secret::Secret;
use yours_testkit::build::person;
use yours_testkit::system::FakeClock;

/// The status of an answer that is ours and not the app's.
async fn ours(stage: &Stage, request: yours_core::ports::guest::PageRequest) -> u16 {
    let before = stage.came().len();
    let seen = stage.visit(ANA, request).await.unwrap();
    assert_eq!(stage.came().len(), before, "it was sent");
    assert_eq!((seen.page.headers, seen.page.body), (vec![], vec![]));
    assert_eq!(seen.operations, []);
    seen.page.status
}

/// A tick, as a person would set it: open the page, send its form.
#[test]
fn a_form_saves_with_the_id_of_the_page_before() {
    play(async {
        let stage = Stage::new().await;
        stage.on("/tick", async |call: Call| {
            assert_eq!(call.put("a", json!({ "done": true })).await, 200);
            page(303, &[("location", "/steps")], "")
        });
        let form = stage.form(ANA).await;
        let body = format!("text=x&_form_id={form}");
        let seen = stage.visit(ANA, post("/tick", &body)).await.unwrap();
        assert_eq!(seen.page.status, 303);
        assert!(seen.operations[0].allowed);
        let done = Ok(Some(json!({ "done": true })));
        assert_eq!(stage.record(ANA, "a").await, done);
        let sent = stage.came().pop().unwrap();
        assert_eq!(sent.form(), form);
        assert_eq!(sent.request.body, body.as_bytes());
        // Nobody followed the redirect.
        assert_eq!(stage.came().len(), 2);
    });
}

#[test]
fn every_page_gets_an_id_of_its_own() {
    play(async {
        let stage = Stage::new().await;
        assert_ne!(stage.form(ANA).await, stage.form(ANA).await);
    });
}

#[test]
fn a_form_without_a_right_id_is_not_sent() {
    play(async {
        let stage = Stage::new().await;
        let form = stage.form(ANA).await;
        let bens = stage.form(BEN).await;
        let (ana, page) = (person(ANA), get("/"));
        let visit = stage.visits.visit(&stage.other_app, &ana, &page);
        visit.await.unwrap();
        let elsewhere = stage.came().pop().unwrap().form();
        for body in [
            "text=x".to_owned(),
            "_form_id=".to_owned(),
            "_form_id=short".to_owned(),
            format!("_form_id={}", "f".repeat(32)),
            format!("_form_id={form}&_form_id={form}"),
            format!("_form_id={form}&%5Fform_id={form}"),
            format!("_form_id={bens}"),
            format!("_form_id={elsewhere}"),
        ] {
            assert_eq!(ours(&stage, post("/tick", &body)).await, 409, "{body}");
        }
        let right = post("/tick", &format!("%5Fform_id={form}"));
        assert_eq!(stage.visit(ANA, right).await.unwrap().page.status, 200);
    });
}

#[test]
fn a_form_works_for_a_day() {
    play(async {
        let stage = Stage::new().await;
        let form = stage.form(ANA).await;
        let request = post("/tick", &format!("_form_id={form}"));
        stage.clock.pass(24 * 3600 - 1);
        let seen = stage.visit(ANA, request.clone()).await;
        assert_eq!(seen.unwrap().page.status, 200);
        stage.clock.pass(1);
        assert_eq!(ours(&stage, request).await, 409);
    });
}

/// An app that opens pages all day does not fill our memory. The router keeps as many for one view.
#[test]
fn only_the_newest_256_forms_of_a_person_on_a_machine_work() {
    play(async {
        let stage = Stage::new().await;
        let first = stage.form(ANA).await;
        let second = stage.form(ANA).await;
        for _ in 0..255 {
            stage.form(ANA).await;
        }
        let status = ours(&stage, post("/tick", &format!("_form_id={first}")));
        assert_eq!(status.await, 409);
        let second = post("/tick", &format!("_form_id={second}"));
        assert_eq!(stage.visit(ANA, second).await.unwrap().page.status, 200);
    });
}

#[test]
fn what_no_browser_form_sends_and_what_is_too_much_is_not_sent() {
    play(async {
        let stage = Stage::new().await;
        let form = stage.form(ANA).await;
        let mut json = post("/tick", &format!("_form_id={form}"));
        json.headers = vec![("content-type".to_owned(), "application/json".to_owned())];
        assert_eq!(ours(&stage, json).await, 403);
        let mut none = post("/tick", &format!("_form_id={form}"));
        none.headers.clear();
        assert_eq!(ours(&stage, none).await, 403);
        let mut body_on_get = get("/");
        body_on_get.body = b"a=b".to_vec();
        assert_eq!(ours(&stage, body_on_get).await, 403);
        let fields = format!("_form_id={form}{}", "&a".repeat(1000));
        assert_eq!(ours(&stage, post("/tick", &fields)).await, 413);
        let long = format!("_form_id={form}&a={}", "x".repeat(1 << 20));
        assert_eq!(ours(&stage, post("/tick", &long)).await, 413);
    });
}

/// A double click. The data service knows the action, and saves once.
#[test]
fn the_same_form_sent_twice_is_the_same_action() {
    play(async {
        let stage = Stage::new().await;
        let form = stage.form(ANA).await;
        let (one, two) = (
            format!("_form_id={form}&text=one"),
            format!("_form_id={form}&text=two"),
        );
        for (path, body) in [("/a", &one), ("/a", &one), ("/a", &two), ("/b", &one)] {
            stage.visit(ANA, post(path, body)).await.unwrap();
        }
        let key = Secret::new(PASS_KEY);
        let sent = stage.came().into_iter().skip(1);
        let actions: Vec<_> = sent
            .map(|call| {
                let pass = verify(&key, &Secret::new(call.pass()), &FakeClock::new(now()));
                pass.unwrap().action
            })
            .collect();
        assert_eq!(actions[0], actions[1]);
        assert_ne!(actions[0], actions[2]);
        assert_ne!(actions[0], actions[3]);
        // As `contracts/pass` writes it.
        let body = base64(one.as_bytes());
        let whole = format!(r#"["{form}","POST","/a","{body}"]"#);
        let hash = yours_core::ids::Hash::of(whole.as_bytes());
        assert_eq!(actions[0].0, hash);
    });
}

fn base64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// The caller cannot hand the app another pass or tell it who it is.
#[test]
fn only_the_headers_of_the_router_go_in_and_out() {
    play(async {
        let stage = Stage::new().await;
        stage.on("/", async |_| {
            let headers = [
                ("Content-Type", "text/html"),
                ("set-cookie", "a=b"),
                ("x-secret", "1"),
            ];
            page(200, &headers, "home")
        });
        let mut request = get("/");
        for (name, value) in [
            ("accept-language", "ro"),
            ("x-app-pass", "mine"),
            ("X-App-Form-Id", "mine"),
            ("cookie", "a=b"),
            ("x-vm-id", "somebody"),
        ] {
            request.headers.push((name.to_owned(), value.to_owned()));
        }
        let seen = stage.visit(ANA, request).await.unwrap().page;
        let names = seen
            .headers
            .iter()
            .map(|(name, _)| name.to_ascii_lowercase());
        assert_eq!(names.collect::<Vec<_>>(), ["content-type"]);
        let sent = stage.came().pop().unwrap().request.headers;
        let mut names: Vec<_> = sent
            .iter()
            .map(|(name, _)| name.to_ascii_lowercase())
            .collect();
        names.sort();
        assert_eq!(names, ["accept-language", "x-app-form-id", "x-app-pass"]);
        assert!(sent.iter().all(|(_, value)| value != "mine"));
    });
}

#[test]
fn a_redirect_comes_back_as_the_browser_would_get_it() {
    for (location, right) in [
        ("/steps?a=b", Some("/steps?a=b")),
        ("other", Some("/folder/other")),
        ("http://localhost/steps", Some("/steps")),
        ("https://example.test/steps", None),
        ("//example.test/steps", None),
    ] {
        play(async {
            let stage = Stage::new().await;
            stage.on("/folder/page", move |_| async move {
                page(302, &[("location", location)], "")
            });
            let seen = stage.visit(ANA, get("/folder/page")).await;
            match right {
                Some(right) => {
                    let page = seen.unwrap().page;
                    assert_eq!(page.status, 302);
                    let to = page.headers.iter().find(|(name, _)| name == "location");
                    assert_eq!(to.unwrap().1, right);
                }
                None => {
                    let Err(VisitError::NotShown { why }) = seen else {
                        panic!("{location}: {seen:?}");
                    };
                    assert!(!why.contains("example"), "it has text of the app: {why}");
                }
            }
            assert_eq!(stage.came().len(), 1);
        });
    }
}

/// The router shows none of these to anybody, and the version is at fault. "No answer" would say that we
/// don't know.
#[test]
fn an_answer_that_nobody_would_see_is_not_shown() {
    let twice: &[(&str, &str)] = &[("content-type", "text/html"), ("content-type", "app-text")];
    let broken: &[(&str, &str)] = &[("content-type", "app-text\u{1}")];
    for (status, headers) in [(302, &[][..]), (200, twice), (200, broken), (150, &[][..])] {
        play(async {
            let stage = Stage::new().await;
            stage.on(
                "/",
                move |_| async move { page(status, headers, "app-text") },
            );
            let seen = stage.visit(ANA, get("/")).await;
            let Err(VisitError::NotShown { why }) = seen else {
                panic!("{status} {headers:?}: {seen:?}");
            };
            assert!(!why.contains("app-text"), "{why}");
        });
    }
}

/// Whoever compares pages takes this one out and no other, so it has to be exactly the one that the app got.
#[test]
fn the_observation_says_which_id_the_app_was_given() {
    play(async {
        let stage = Stage::new().await;
        let given = async |request| {
            let seen = stage.visit(ANA, request).await.unwrap();
            seen.form_id.map(|id| id.to_string())
        };
        let last = || Some(stage.came().pop().unwrap().form());
        let first = given(get("/")).await;
        assert_eq!(first, last());
        let second = given(get("/")).await;
        assert_eq!(second, last());
        assert_ne!(first, second);

        // With a form it is the one that came in.
        let form = stage.form(ANA).await;
        let request = post("/tick", &format!("_form_id={form}"));
        assert_eq!(given(request).await, Some(form));

        // A style file gets one too, and nobody can send that.
        let mut style = get("/app.css");
        let header = ("sec-fetch-dest".to_owned(), "style".to_owned());
        style.headers.push(header);
        assert_eq!(given(style).await, last());

        // This answer is ours, and the app was asked nothing.
        let came = stage.came().len();
        assert_eq!(given(post("/tick", "_form_id=short")).await, None);
        assert_eq!(stage.came().len(), came);
    });
}
