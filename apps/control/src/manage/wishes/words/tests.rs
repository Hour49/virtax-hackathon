//! What the table in `tests/wishes/words.rs` leaves open. The sentences stand there, so none is repeated here.

use super::{Around, NotSent, Shows, page};
use crate::frame::{ManagePage, Says};
use crate::manage::wishes::places::Unsure;
use crate::manage::wishes::stands::{App, At, Became, Choice, Earlier, NotHere, Now, Page};
use yours_core::access::Role;
use yours_core::text::Text;
use yours_core::version::WishWords;
use yours_testkit::build::{school_time, version, wish};
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::{Card, No};
use yours_wishes::owner::ForOwner;

fn text(words: &str) -> WishWords {
    Text::new(words).unwrap()
}

fn no_field(_: &str) -> String {
    String::new()
}

/// A pupil, and an AI is set up.
fn around() -> Around<'static> {
    Around {
        bar: "",
        app: "https://app.yours.test/",
        trial: "https://try.yours.test/",
        role: Some(Role::Pupil),
        now: school_time(),
        has_ai: true,
        note: None,
        number: "0123",
        field: &no_field,
    }
}

/// `/`, with an app that an update left behind and a wish that came to nothing. Both have these words.
fn first(
    now: &Now,
    words: &str,
    problem: Option<&Problem>,
    not_here: Option<NotHere>,
    around: &Around<'_>,
) -> ManagePage<'static> {
    let left_behind = App {
        version: wish("steps"),
        words: Some(text(words)),
        is: Choice::LeftBehind,
    };
    let not_kept = Earlier {
        wish: version("clock"),
        words: text(words),
        became: Became::NotKept,
    };
    let shown = Page {
        now: now.clone(),
        apps: vec![left_behind],
        earlier: vec![not_kept],
        not_here,
    };
    let shows = Shows::First {
        page: &shown,
        still: false,
        problem,
    };
    page(&shows, around)
}

/// Every state of `/`, and whether a wish that somebody sends then is taken.
fn states() -> Vec<(Now, bool)> {
    let words = || text("Tick off steps.");
    let working = Now::Working {
        words: words(),
        since: Some(school_time()),
        at: At::WritesTest,
        try_number: 1,
        asks_if_okay: true,
    };
    let trying = Trying {
        wish: version("steps"),
        until: school_time().plus(60),
        says: "It ticks two steps.".to_owned(),
        not_noticed: vec![],
        not_looked_at: vec![],
        cards: vec![],
        owner_checks: yours_wishes::build::OwnerChecks::Passed,
    };
    let ready = Now::Ready {
        words: words(),
        trying,
        unsure: Unsure::default(),
    };
    let in_line = Now::InLine {
        words: words(),
        before: 0,
    };
    let not_built = Now::NotBuilt {
        words: words(),
        no: No::Scripts,
    };
    vec![
        (Now::NoWish, true),
        (
            Now::Again {
                words: words(),
                card: None,
            },
            true,
        ),
        (
            Now::Again {
                words: words(),
                card: Some(Card::new("The list is on a page of its own.").unwrap()),
            },
            true,
        ),
        (in_line, false),
        (working, false),
        (Now::Waits { words: words() }, false),
        (ready, false),
        (Now::Own { words: None }, true),
        (Now::Normal, true),
        (Now::Over { words: words() }, true),
        (not_built, true),
        (Now::OutOfDate { words: words() }, true),
    ]
}

/// While one is open, no other wish is taken, nor on the app of somebody else or on a version from before the last
/// update, and without an AI there is none at all. A field or "Ask again" would lead nowhere then.
#[test]
fn a_page_asks_for_a_wish_only_if_it_would_be_taken() {
    use NotHere::{AnothersWish, OldVersion};
    for (now, is_taken) in states() {
        for (has_ai, not_here) in [
            (true, None),
            (true, Some(AnothersWish)),
            (true, Some(OldVersion)),
            (false, None),
            (false, Some(AnothersWish)),
            (false, Some(OldVersion)),
        ] {
            let around = Around { has_ai, ..around() };
            let body = first(&now, "Tick off steps.", None, not_here, &around).body;
            let asks = is_taken && has_ai && not_here.is_none();
            let when = format!("{now:?}, AI: {has_ai}, not here: {not_here:?}");
            assert_eq!(body.contains("<textarea"), asks, "{when}");
            assert_eq!(body.contains("/?again="), asks, "{when}");
        }
    }
}

/// It answers a form. The browser would ask for the address of that form, and there is no page.
#[test]
fn a_page_that_tells_of_a_problem_never_loads_itself_again() {
    let mut followed = 0;
    for (now, _) in states() {
        let loads_again = |problem| {
            let page = first(&now, "Tick off steps.", problem, None, &around());
            // The page says it, too.
            let says_so = page.body.contains("/?still");
            assert_eq!(page.again_after.is_some(), says_so, "{now:?}");
            says_so
        };
        followed += usize::from(loads_again(None));
        assert!(!loads_again(Some(&Problem::Updating)), "{now:?}");
    }
    assert_eq!(followed, 3, "in line, being built, and while it waits");
}

/// Whatever went wrong, no program and no log may read it as "done".
#[test]
fn a_problem_is_never_answered_as_fine() {
    let why = || "the disk is full".to_owned();
    for problem in [
        Problem::NoSuchWish,
        Problem::Changed,
        Problem::OtherTrial,
        Problem::Owner {
            reason: ForOwner::Refused,
            why: why(),
        },
        Problem::Updating,
        Problem::TooManyRecords,
        Problem::Later {
            kind: "virtax: no answer",
            why: why(),
        },
    ] {
        let page = first(
            &Now::Normal,
            "Tick off steps.",
            Some(&problem),
            None,
            &around(),
        );
        assert_ne!(page.says, Says::Fine, "{problem:?}");
        assert!(page.body.contains("class=\"problem\""), "{problem:?}");
    }
}

/// A screen reader says with the field what went wrong, the example, and where the words go.
#[test]
fn the_field_names_all_that_belongs_to_it() {
    let no_wish = |role| {
        let around = Around { role, ..around() };
        first(&Now::NoWish, "Tick off steps.", None, None, &around).body
    };
    // Whoever has no role that we know gets no example: it would be for somebody else.
    let (teacher, nobody) = (no_wish(Some(Role::Teacher)), no_wish(None));
    assert!(teacher.contains("id=\"example\"") && !nobody.contains("example"));

    let not_sent = |why| {
        let typed = "And a clock.";
        page(&Shows::NotSent { typed, why }, &around()).body
    };
    let noted = Around {
        note: Some("One.\nTwo."),
        ..around()
    };
    let noted = first(&Now::NoWish, "Tick off steps.", None, None, &noted).body;
    for body in [teacher, nobody, not_sent(NotSent::Empty), noted] {
        let (_, named) = body.split_once("aria-describedby=\"").unwrap();
        let named: Vec<_> = named.split_once('"').unwrap().0.split(' ').collect();
        for id in &named {
            let there = body.matches(&format!(" id=\"{id}\"")).count();
            assert_eq!(there, 1, "{id} in {body}");
        }
        // And the field itself, for its label.
        assert_eq!(body.matches(" id=\"").count(), named.len() + 1, "{body}");
    }
}

/// Only the class app has a school. And we don't know what somebody in another app could want, so there is no example.
#[test]
fn the_pages_of_a_wish_in_an_app_package_speak_of_no_school() {
    let admin = Role::of(&["admin".to_owned()].into());
    for (role, is_school) in [(Role::Teacher, true), (admin, false)] {
        let around = Around {
            role: Some(role),
            ..around()
        };
        let tests = Now::Working {
            words: text("Tick off steps."),
            since: None,
            at: At::RunsTest,
            try_number: 1,
            asks_if_okay: true,
        };
        let waits = first(&tests, "Tick off steps.", None, None, &around).body;
        assert_eq!(waits.contains("in an invented school"), is_school);
        assert_eq!(waits.contains("with invented people"), !is_school);
        let body = first(&Now::NoWish, "Tick off steps.", None, None, &around).body;
        assert_eq!(body.contains("id=\"example\""), is_school, "{body}");
    }
}

/// Whoever runs the program can say what happens to the words, in place of our sentence about the AI service.
/// Nothing else on the page changes, and without a note nothing at all.
#[test]
fn a_note_stands_only_in_the_place_of_our_sentence() {
    let body = |now: &Now, note| {
        let around = Around { note, ..around() };
        first(now, "Tick off steps.", None, None, &around).body
    };
    let forms = states().into_iter().filter(|(_, is_taken)| *is_taken);
    for (now, _) in forms {
        let ours = body(&now, None);
        let (before, rest) = ours.split_once("<p id=\"ai\">").unwrap();
        let (_, after) = rest.split_once("</p>").unwrap();
        for (note, shown) in [
            ("One.", "<p>One.</p>"),
            (
                "One.\nTwo.\r\n \n\n Three.\n",
                "<p>One.</p><p>Two.</p><p>Three.</p>",
            ),
            ("<b>\"1\" & 2", "<p>&lt;b&gt;&quot;1&quot; &amp; 2</p>"),
        ] {
            let expected = format!("{before}<div id=\"ai\">{shown}</div>{after}");
            assert_eq!(body(&now, Some(note)), expected, "{note:?}, {now:?}");
        }
        for nothing in ["", " ", "\n \t\r\n"] {
            assert_eq!(body(&now, Some(nothing)), ours, "{nothing:?}, {now:?}");
        }
    }
}

/// Somebody who can't see the page would hear 4,096 characters before the next button.
#[test]
fn a_long_wish_is_not_read_out_at_every_button() {
    // The cut is before a letter of two bytes, and "&" is longer as markup.
    let long = "ă&".repeat(2_048);
    let body = first(&Now::Normal, &long, None, None, &around()).body;
    let names: Vec<_> = body.split("aria-label=\"").skip(1).collect();
    assert_eq!(names.len(), 2, "one for each \"Ask again\"");
    for name in names {
        let (name, _) = name.split_once('"').unwrap();
        let name = name.replace("&amp;", "&");
        assert!(name.contains("ă&ă&") && name.ends_with('…'), "{name}");
        assert!(name.chars().count() < 100, "{name}");
    }
    // The page still has all of it.
    assert!(body.contains(&long.replace('&', "&amp;")));
}

/// When nobody knows if a wish arrived, its number comes back out of the request.
#[test]
fn the_number_of_a_form_is_text() {
    let around = Around {
        number: "\"><script>steal()</script>",
        ..around()
    };
    let shows = Shows::NotSent {
        typed: "And a clock.",
        why: NotSent::NoAnswer,
    };
    let body = page(&shows, &around).body;
    assert!(
        body.contains("steal()") && !body.contains("<script"),
        "{body}"
    );
}
