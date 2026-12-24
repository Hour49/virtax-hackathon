//! No text from outside becomes markup on any page, and nobody reads what is only for the owner.

use crate::reader::{assert_harmless, everything};
use crate::words::{alone, first, made, text};
use control::frame::ManagePage;
use control::manage::wishes::places::Unsure;
use control::manage::wishes::stands::{App, Became, Choice, Earlier, Now, Page};
use control::manage::wishes::words::{NotSent, Shows};
use yours_core::formats::Label;
use yours_core::serves::AppVersion;
use yours_testkit::build::{school_time, version, wish};
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::No;

/// It gets out of an attribute, a text field, a title and a comment.
const NASTY: &str =
    "\"'></textarea></title>--><script>steal()</script>&amp;<img src=x onerror=steal()>";
const SECRET: &str = "the disk of machine-7 is full";

/// Every page with a text from outside, and that text.
fn pages() -> Vec<(&'static str, ManagePage<'static>)> {
    let words = &text(NASTY);
    let (id, typed) = (&version("steps"), NASTY);
    let trying = &Trying {
        wish: version("steps"),
        until: school_time().plus(86_400),
        says: NASTY.to_owned(),
        not_noticed: vec![],
        not_looked_at: vec![],
    };
    // The name of a file can have no such letters. This is one more lock.
    let unsure = &Unsure {
        places: vec![NASTY.to_owned()],
        parts: vec![NASTY.to_owned()],
    };
    let of = |now| made(&first(&alone(now)));
    let words = || words.clone();
    let below = Page {
        now: Now::Normal,
        apps: vec![App {
            version: wish("steps"),
            words: Some(words()),
            is: Choice::Possible,
        }],
        earlier: vec![Earlier {
            wish: version("notes"),
            words: words(),
            became: Became::NotKept,
        }],
    };
    let ready = Now::Ready {
        words: words(),
        trying: trying.clone(),
        unsure: unsure.clone(),
    };
    let look_at = Label::new(NASTY).unwrap();
    vec![
        (
            "in line",
            of(Now::InLine {
                words: words(),
                before: 0,
            }),
        ),
        ("it waits", of(Now::Waits { words: words() })),
        ("ready", of(ready)),
        (
            "their app",
            of(Now::Own {
                words: Some(words()),
            }),
        ),
        ("again", of(Now::Again { words: words() })),
        ("over", of(Now::Over { words: words() })),
        ("out of date", of(Now::OutOfDate { words: words() })),
        (
            "already",
            of(Now::NotBuilt {
                words: words(),
                no: No::Already { look_at },
            }),
        ),
        ("the lists", made(&first(&below))),
        (
            "yes?",
            made(&Shows::Yes {
                words: &words(),
                trying,
                unsure,
                problem: None,
            }),
        ),
        (
            "no?",
            made(&Shows::No {
                wish: id,
                words: &words(),
                problem: None,
            }),
        ),
        ("one at a time", made(&Shows::OneAtATime { typed })),
        (
            "not sent",
            made(&Shows::NotSent {
                typed,
                why: NotSent::NoAnswer,
            }),
        ),
        ("signed out", made(&Shows::SignedOut { typed })),
        ("no session", made(&Shows::NoAnswer { typed })),
        ("no AI", made(&Shows::NoAi { typed })),
        (
            "it ends",
            made(&Shows::EndsTheWish {
                wish: id,
                words: &words(),
                to: &AppVersion::Main,
            }),
        ),
    ]
}

#[test]
fn nothing_becomes_markup() {
    for (name, page) in pages() {
        assert_harmless(&page.body);
        // To the letter, or the person sees something else than they wrote.
        let is_there = everything(&page.body)
            .iter()
            .any(|text| text.contains(NASTY));
        assert!(is_there, "{name}: {}", page.body);
        assert!(!page.title.contains("script"), "{name}");
    }
}

/// A text field drops the first line break, so a wish that begins with one would come back shorter.
#[test]
fn typed_words_come_back_to_the_letter() {
    let typed = "\n  One\r\n\ttwo  ";
    for page in [
        made(&Shows::NotSent {
            typed,
            why: NotSent::TooOld,
        }),
        made(&Shows::OneAtATime { typed }),
        made(&Shows::SignedOut { typed }),
        made(&Shows::NoAnswer { typed }),
        made(&Shows::NoAi { typed }),
        made(&first(&alone(Now::Over { words: text(typed) }))),
    ] {
        let given = everything(&page.body);
        assert!(given.iter().any(|text| text == typed), "{given:?}");
    }
}

/// `why` can repeat what virtax or an app said.
#[test]
fn what_is_for_the_owner_is_on_no_page() {
    let why = || SECRET.to_owned();
    let (words, trying) = (
        &text("Tick off steps."),
        &Trying {
            wish: version("steps"),
            until: school_time(),
            says: "It ticks two steps.".to_owned(),
            not_noticed: vec![],
            not_looked_at: vec![],
        },
    );
    let unsure = &Unsure::default();
    let not_built = Now::NotBuilt {
        words: words.clone(),
        no: No::Owner { why: why() },
    };
    let not_built = alone(not_built);
    for problem in [Problem::Later { why: why() }, Problem::Owner { why: why() }] {
        let problem = Some(&problem);
        for page in [
            made(&Shows::Yes {
                words,
                trying,
                unsure,
                problem,
            }),
            made(&Shows::No {
                wish: &trying.wish,
                words,
                problem,
            }),
            made(&Shows::First {
                page: &not_built,
                still: false,
                problem,
            }),
        ] {
            assert!(page.body.contains("<h1>"), "{}", page.body);
            assert!(!page.body.contains(SECRET), "{}", page.body);
        }
    }
}
