//! Steps that cannot be done in some worlds, or in none.

use crate::site::*;
use serde_json::{Value, json};
use yours_core::ports::guest::DialError;
use yours_core::ports::versions::VisitError;
use yours_core::version::Verdict;
use yours_updates::compare::NoPage;

const LINK: &str = "<a href=\"/steps\">Steps</a>";

fn follow(link: &str) -> Value {
    json!({"follow": {"link": link}})
}

/// The wish brings a page, and so do both versions. The other worlds get there by its address, so there is
/// something to compare with, and they go on from there.
#[test]
fn a_world_that_cannot_do_a_step_opens_the_address_where_the_wish_ended() {
    let save =
        json!({"submit": {"form": {"label": "Save"}, "fields": [{"label": "Note", "value": "x"}]}});
    let field = "<label>Note <input name=\"n\"></label>";
    let form =
        format!("<form method=\"post\" action=\"/save\">{field}<button>Save</button></form>");
    let open = |inside: &str| format!("<form method=\"post\" action=\"/save\">{inside}</form>");
    for (step_two, with_it, without) in [
        (follow("Steps"), LINK, String::new()),
        (follow("Steps"), LINK, LINK.repeat(2)),
        (follow("Steps"), LINK, "<a>Steps</a>".to_owned()),
        (
            follow("Steps"),
            LINK,
            "<a href=\"https://elsewhere.test/steps\">Steps</a>".to_owned(),
        ),
        // A browser goes somewhere else from such a page, so nothing on it is followed.
        (
            follow("Steps"),
            LINK,
            format!("<base href=\"/other/\">{LINK}"),
        ),
        (save.clone(), &*form, String::new()),
        (save.clone(), &*form, form.repeat(2)),
        (save.clone(), &*form, open("<button>Save</button>")),
        (save.clone(), &*form, open(field)),
        (
            save.clone(),
            &*form,
            open(&format!("{field}<button disabled>Save</button>")),
        ),
        (save.clone(), &*form, form.replace("method=\"post\"", "")),
        (save, &*form, form.replace("/save", "//elsewhere.test/save")),
    ] {
        let stage = stage(json!([{"open": "/"}, step_two, follow("On")]));
        stage.all("GET /", html(&without));
        for world in [A_PLUS, B_PLUS] {
            stage.at(world, "GET /", html(with_it));
            stage.at(world, "POST /save", redirect(303, "/steps?saved=1"));
            stage.at(world, "GET /steps", redirect(303, "/steps?saved=1"));
        }
        for world in 0..5 {
            let page = format!("page {world} <a href=\"/on{world}\">On</a>");
            stage.at(world, "GET /steps?saved=1", html(&page).with(&["me.get"]));
            stage.at(world, &format!("GET /on{world}"), html(""));
        }
        let input = stage.records();
        for (world, run) in five(&input).into_iter().enumerate() {
            let its = step(run, 2);
            assert_eq!(its.possible, [A_PLUS, B_PLUS].contains(&world), "{without}");
            assert_eq!(its.address, "/steps?saved=1");
            assert!(text(its).contains(&format!("page {world}")));
            assert_eq!(operations(its), ["me.get"]);
            let next = step(run, 3);
            assert!(next.possible, "it goes on from there");
            assert_eq!(next.address, format!("/on{world}"));
        }
        let expected = ["GET /", "GET /steps?saved=1", "GET /on0"];
        assert_eq!(stage.asked(A), expected, "{without}");
    }
}

/// A+ first, then A, A2, B and B+: whatever the wish did, and if it took the step away, what the app did.
#[test]
fn which_world_gives_the_address() {
    let order = [A_PLUS, A, A2, B, B_PLUS];
    for mask in 1..32_u8 {
        let can = |world: usize| mask & (1 << world) != 0;
        let stage = stage(json!([{"open": "/"}, follow("Steps")]));
        for world in 0..5 {
            let link = format!("<a href=\"/from{world}\">Steps</a>");
            stage.at(world, "GET /", html(if can(world) { &link } else { "" }));
            for from in 0..5 {
                stage.at(world, &format!("GET /from{from}"), html(""));
            }
        }
        let first = order.into_iter().find(|world| can(*world)).unwrap();
        let input = stage.records();
        for (world, run) in five(&input).into_iter().enumerate() {
            let from = if can(world) { world } else { first };
            assert_eq!(step(run, 2).address, format!("/from{from}"), "{mask:05b}");
            assert_eq!(step(run, 2).possible, can(world), "{mask:05b}");
        }
        assert_eq!(stage.seen().len(), 10, "{mask:05b}");
    }
}

/// That says nothing against a version, and the steps after it are still compared.
#[test]
fn a_step_that_no_world_can_do_sends_nothing() {
    let steps = json!([{"open": "/"}, follow("Steps"), follow("Steps"), follow("On")]);
    let stage = stage(steps);
    let page = "<link rel=\"stylesheet\" href=\"/app.css\"><a href=\"/on\">On</a>";
    stage.all("GET /app.css", css("p { margin: 0 }"));
    stage.all("GET /", redirect(302, "/home?of=me"));
    stage.all("GET /home?of=me", html(page).with(&["me.get"]));
    stage.all("GET /on", html("there"));
    let input = stage.records();
    for (world, run) in five(&input).into_iter().enumerate() {
        let first = step(run, 1);
        assert_eq!(first.styles.len(), 1);
        for number in [2, 3] {
            let again = step(run, number);
            assert!(!again.possible);
            assert_eq!(again.address, "/home?of=me");
            assert_eq!(again.page, first.page);
            assert_eq!(again.styles, first.styles);
            // Written down once more, they would look as if they had happened twice.
            assert_eq!(operations(again), [""; 0]);
        }
        assert!(step(run, 4).possible);
        let asked = ["GET /", "GET /home?of=me", "GET /app.css", "GET /on"];
        assert_eq!(stage.asked(world), asked);
    }
}

/// The live school does not have what the check of the wish needs, for example a task that it follows. All five worlds
/// are the same then, and the check itself has passed on the invented school. So the owner has to read that nobody has
/// seen this part of the wish with live data. The steps behind the first one can't be done because of it.
#[test]
fn the_first_step_of_the_check_that_no_world_can_do_is_named() {
    let steps = json!([{"open": "/"}, follow("Steps"), follow("On"), {"open": "/last"}]);
    for can in [&[][..], &[A_PLUS], &[B_PLUS], &[A, A2, A_PLUS, B, B_PLUS]] {
        let mut stage = stage(steps.clone());
        stage.app.known_pages = ["/".to_owned()].into();
        for page in ["GET /", "GET /on", "GET /last"] {
            stage.all(page, html(""));
        }
        stage.all("GET /steps", html("<a href=\"/on\">On</a>"));
        for world in can {
            stage.at(*world, "GET /", html(LINK));
        }
        let compared = stage.compares().unwrap();
        assert_eq!(compared.verdict, Verdict::Passed, "it is no fault");
        let named = can
            .is_empty()
            .then(|| "journey check, step 2, on /".to_owned());
        assert_eq!(compared.not_seen.check_step, named, "{can:?} can do it");
    }
}

/// Such a step in a journey of the owner is about the whole app, and not about this wish.
#[test]
fn a_step_of_another_journey_is_not_named_there() {
    let mut stage = stage(json!([{"open": "/"}]));
    let steps = json!([{"open": "/"}, follow("Steps")]);
    stage.app.journeys = vec![journey("day", &[("pupil-1", steps)])];
    stage.all("GET /", html(""));
    let compared = stage.compares().unwrap();
    assert_eq!(compared.verdict, Verdict::Passed);
    assert_eq!(compared.not_seen.check_step, None);
}

/// The address is the one that was asked for, and the step was possible. It is not the next world's turn.
#[test]
fn a_wish_that_ended_without_a_page_still_gives_the_address() {
    let not_shown = VisitError::NotShown {
        why: "a header is there twice".to_owned(),
    };
    let silent = DialError::NoAnswer {
        why: "it hung up".to_owned(),
    };
    for end in [fails(not_shown), fails(silent), fails(DialError::TooLarge)] {
        let stage = stage(json!([{"open": "/"}, follow("Steps")]));
        stage.all("GET /", html(""));
        stage.at(A_PLUS, "GET /", html(LINK));
        stage.at(B, "GET /", html("<a href=\"/other\">Steps</a>"));
        stage.all("GET /steps", html(""));
        stage.all("GET /other", html(""));
        stage.at(A_PLUS, "GET /steps", end);
        let input = stage.records();
        assert!(step(&input.a_plus, 2).possible);
        for run in [&input.a, &input.a2, &input.b_plus] {
            assert_eq!(step(run, 2).address, "/steps");
            assert!(!step(run, 2).possible);
        }
        assert_eq!(step(&input.b, 2).address, "/other");
    }
}

/// It has no page to look at. The others have done the step, so it can open their address, or a new page.
#[test]
fn after_an_answer_that_is_not_shown_only_an_address_helps() {
    let steps = json!([{"open": "/"}, follow("Steps"), {"open": "/last"}]);
    let not_shown = VisitError::NotShown {
        why: "a header is there twice".to_owned(),
    };
    for world in 0..5 {
        let stage = stage(steps.clone());
        stage.all("GET /", html(LINK));
        stage.all("GET /steps", html(""));
        stage.all("GET /last", html(""));
        stage.at(world, "GET /", fails(not_shown.clone()));
        let input = stage.records();
        for (number, run) in five(&input).into_iter().enumerate() {
            let is_it = number == world;
            assert_eq!(step(run, 1).page.is_err(), is_it);
            assert_eq!(step(run, 2).possible, !is_it);
            assert_eq!(step(run, 2).address, "/steps");
            assert!(step(run, 2).page.is_ok());
            assert!(step(run, 3).possible);
        }
    }
}

/// Nobody can go on, so each world has what it had: this one has no page.
#[test]
fn a_world_without_a_page_writes_that_down_once_more() {
    let stage = stage(json!([{"open": "/"}, follow("Steps")]));
    stage.all("GET /", html(""));
    let not_shown = VisitError::NotShown {
        why: "a header is there twice".to_owned(),
    };
    stage.at(B, "GET /", fails(not_shown));
    let input = stage.records();
    assert_eq!(no_page(step(&input.b, 2)), Some(NoPage::NotShown));
    assert!(!step(&input.b, 2).possible);
    assert_eq!(step(&input.b, 2).address, "/");
    assert!(step(&input.a, 2).page.is_ok());
    assert_eq!(stage.seen().len(), 5);
}
