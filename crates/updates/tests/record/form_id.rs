//! The form ID is another one in each world. Only the one that the app was given for this page is taken out
//! before the pages are compared.

use crate::site::*;
use serde_json::json;
use yours_updates::record::FORM_ID;

/// The form ID that a world gives for its page with this number.
fn id(world: usize, page: usize) -> String {
    format!("{:032x}", 0xabc0 + world * 16 + page)
}

fn form(id: &str) -> String {
    format!(
        "<form method=\"post\" action=\"/save\"><input type=\"hidden\" name=\"_form_id\" value=\"{id}\">\
         <button>Save</button></form><p data-id='{id}'>{id}</p>"
    )
}

/// Everywhere on the page. What is sent is still the real one, or the router would refuse it.
#[test]
fn the_id_that_the_app_was_given_becomes_one_fixed_word() {
    let stage = stage(json!([
        {"open": "/"},
        {"submit": {"form": {"label": "Save"}, "fields": []}},
    ]));
    for world in 0..5 {
        let given = id(world, 1);
        stage.at(world, "GET /", html(&form(&given)).given(&given));
        stage.at(world, "POST /save", redirect(303, "/saved").given(&given));
        // The page after the redirect has an ID of its own.
        let next = id(world, 2);
        stage.at(world, "GET /saved", html(&form(&next)).given(&next));
    }
    let input = stage.records();
    for (world, run) in five(&input).into_iter().enumerate() {
        for number in [1, 2] {
            assert_eq!(text(step(run, number)).matches(FORM_ID).count(), 3);
            let its = &step(run, number).page;
            assert_eq!(*its, step(&input.a, number).page, "{}", NAMES[world]);
        }
        let mut seen = stage.seen().into_iter();
        let sent = seen.find(|seen| seen.world == world && seen.what == "POST /save");
        let body = format!("_form_id={}", id(world, 1));
        assert!(sent.unwrap().body.starts_with(&body));
    }
    // No ID looks like it.
    assert!(FORM_ID.chars().any(|one| !one.is_ascii_hexdigit()));
}

/// The router would take none of these, so nobody could save anything with this page.
#[test]
fn any_other_id_stays_as_it_is() {
    let given = id(B_PLUS, 2);
    let made_up = "f".repeat(32);
    let of_the_page_before = id(B_PLUS, 1);
    let of_another_world = id(B, 2);
    let in_capitals = given.to_uppercase();
    for wrong in [
        &made_up,
        &of_the_page_before,
        &of_another_world,
        &in_capitals,
    ] {
        let stage = stage(json!([{"open": "/"}, {"open": "/form"}]));
        for world in 0..5 {
            let (first, second) = (id(world, 1), id(world, 2));
            stage.at(world, "GET /", html(&form(&first)).given(&first));
            stage.at(world, "GET /form", html(&form(&second)).given(&second));
        }
        stage.at(B_PLUS, "GET /form", html(&form(wrong)).given(&given));
        let input = stage.records();
        assert_eq!(step(&input.a, 2).page, step(&input.b, 2).page);
        let its = text(step(&input.b_plus, 2));
        assert_eq!(its.matches(wrong.as_str()).count(), 3, "{wrong}");
        assert!(!its.contains(FORM_ID));
    }
}

/// Our word is in our code, and everybody can read that. A page with it has no form that works.
#[test]
fn a_page_that_writes_the_word_itself_is_another_page() {
    let stage = stage(json!([{"open": "/form"}]));
    for world in 0..5 {
        let given = id(world, 1);
        stage.at(world, "GET /form", html(&form(&given)).given(&given));
    }
    let given = id(B_PLUS, 1);
    let both = format!("{}{given}", form(FORM_ID));
    for page in [form(FORM_ID), both] {
        stage.at(B_PLUS, "GET /form", html(&page).given(&given));
        let input = stage.records();
        let count = |run| text(step(run, 1)).matches(FORM_ID).count();
        assert_eq!(count(&input.b), 3);
        assert!(count(&input.b_plus) < 3);
        assert_ne!(step(&input.b, 1).page, step(&input.b_plus, 1).page);
    }
}

/// Only this ID is taken out. A page without one, and one that is no text, are recorded as they came.
#[test]
fn a_page_without_the_id_is_recorded_as_it_came() {
    let stage = stage(json!([{"open": "/"}, {"open": "/none"}, {"open": "/bytes"}]));
    let given = id(0, 1);
    let bytes = [b"\xff\xfe".as_slice(), given.as_bytes(), b"\xff"].concat();
    stage.all("GET /", html("<p>home</p>").given(&given));
    stage.all("GET /none", html(&form(&given)));
    stage.all("GET /bytes", file(200, "text/html", bytes).given(&given));
    let input = stage.records();
    assert!(text(step(&input.b, 1)).contains("<p>home</p>"));
    // The app was given none, so nobody knows this one.
    assert_eq!(text(step(&input.b, 2)).matches(&given).count(), 3);
    let body = &step(&input.b, 3).page.as_ref().unwrap().body;
    let expected = [b"\xff\xfe".as_slice(), FORM_ID.as_bytes(), b"\xff"].concat();
    assert_eq!(*body, expected);
}
