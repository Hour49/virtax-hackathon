//! The page itself: how it answers, and when it loads again.

use crate::browser::{Ours, assert_harmless, header, text};
use crate::site::Stand;
use crate::stage::play;
use control::frame::{ManagePage, Says, escape};
use std::collections::BTreeSet;
use std::num::NonZeroU8;

const NASTY: &str = "\"'><script>steal()</script>&amp;<img src=x onerror=steal()>";

fn page(body: &str) -> ManagePage<'_> {
    ManagePage {
        says: Says::Fine,
        title: "Your wish",
        body: body.to_owned(),
        again_after: NonZeroU8::new(7),
    }
}

#[test]
fn each_word_has_its_status() {
    play(async {
        let ours = Ours::new().await;
        for (says, status) in [
            (Says::Fine, 200),
            (Says::NotUnderstood, 400),
            (Says::NotThere, 404),
            (Says::NotPossible, 409),
            (Says::Failed, 502),
            (Says::NotNow, 503),
        ] {
            let page = ManagePage {
                says,
                ..page("<main>the body</main>")
            };
            let answer = ours.frame.manage_page(&page);
            assert_eq!(answer.status(), status, "{says:?}");
            let html = String::from_utf8(answer.into_body()).unwrap();
            assert_eq!(text(&html), "the body");
        }
    });
}

#[test]
fn a_title_is_text() {
    play(async {
        let ours = Ours::new().await;
        let body = format!("<main>{}</main>", escape(NASTY));
        let page = ManagePage {
            title: NASTY,
            ..page(&body)
        };
        let answer = ours.frame.manage_page(&page);
        let html = String::from_utf8(answer.into_body()).unwrap();
        assert_harmless(&html);
        assert_eq!(text(&html), NASTY);
    });
}

#[test]
fn it_loads_again_only_when_it_is_asked_to() {
    play(async {
        let ours = Ours::new().await;
        let form = "<form method=\"post\" action=\"/x\"><input type=\"hidden\" name=\"a\" value=\"b\">\
                    <button name=\"c\" value=\"d\">Yes</button></form>";
        for body in ["<main>We are building it.</main>", form] {
            // No address in it: the browser loads the one that it has.
            let answer = ours.frame.manage_page(&page(body));
            assert_eq!(header(&answer, "refresh"), "7", "{body}");
            let once = ManagePage {
                again_after: None,
                ..page(body)
            };
            let answer = ours.frame.manage_page(&once);
            assert_eq!(header(&answer, "refresh"), "", "{body}");
        }
    });
}

/// Whoever types would lose it.
#[test]
fn a_page_with_something_to_fill_in_never_loads_again() {
    play(async {
        let ours = Ours::new().await;
        for field in [
            "<input name=\"release\">",
            "<input type=\"text\" name=\"release\">",
            "<INPUT TYPE=\"checkbox\" name=\"a\">",
            "<input\nname=\"release\">",
            "<textarea name=\"words\"></textarea>",
            "<select name=\"a\"><option>b</option></select>",
        ] {
            let hidden = "<input type=\"hidden\" name=\"a\" value=\"b\">";
            for body in [
                format!("<form method=\"post\">{hidden}{field}</form>"),
                format!("<form method=\"post\">{field}{hidden}</form>"),
            ] {
                let answer = ours.frame.manage_page(&page(&body));
                assert_eq!(answer.status(), 200);
                assert_eq!(header(&answer, "refresh"), "", "{body}");
            }
        }
        // Words that only speak of a field are text.
        let words = format!("<p>{}</p>", escape("<textarea> <input> <select>"));
        let answer = ours.frame.manage_page(&page(&words));
        assert_eq!(header(&answer, "refresh"), "7");
    });
}

#[test]
fn a_failure_shows_no_reason_and_does_not_guess() {
    play(async {
        let ours = Ours::new().await;
        let answer = ours
            .frame
            .manage_failed(&"the file ledger.sqlite is locked");
        assert_eq!(answer.status(), 502);
        let html = String::from_utf8(answer.into_body()).unwrap();
        assert!(!html.contains("ledger.sqlite"));
        let text = text(&html);
        assert!(text.contains("We don't know"), "{text}");
        // That is what the page on `app` says, where people sign in and out.
        assert!(!text.contains("signed in"), "{text}");
    });
}
