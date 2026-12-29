//! No text from outside becomes markup on any page, and nobody reads what is only for the owner.

use crate::reader::{assert_harmless, everything};
use crate::words::{alone, first, made, made_without_ai, text};
use control::frame::ManagePage;
use control::manage::wishes::places::Unsure;
use control::manage::wishes::stands::{App, Became, Choice, Earlier, NotHere, Now, Page};
use control::manage::wishes::words::{NotSent, Shows};
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_testkit::build::{school_time, version, wish};
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::{Card, Misses, No, OwnerChecks};
use yours_wishes::owner::ForOwner;

/// It gets out of an attribute, a text field, a title and a comment.
const NASTY: &str =
    "\"'></textarea></title>--><script>steal()</script>&amp;<img src=x onerror=steal()>";
const NASTY_CARD: &str =
    "\"'></a></textarea></title>--><script>lie()</script><img src=x onerror=lie()>";
const SECRET: &str = "the disk of machine-7 is full";

/// As `NASTY`, but as short as a card has to be.
fn nasty_card() -> Card {
    Text::new(NASTY_CARD).unwrap()
}

fn trying() -> Trying {
    Trying {
        wish: version("steps"),
        until: school_time().plus(86_400),
        says: NASTY.to_owned(),
        not_noticed: vec![],
        not_looked_at: vec![],
        cards: vec![nasty_card()],
        owner_checks: OwnerChecks::Fails {
            role: Role::Pupil,
            misses: Misses::Text(Text::new(NASTY).unwrap()),
        },
    }
}

/// The name of a file can have no such letters. This is one more lock.
fn unsure() -> Unsure {
    Unsure {
        places: vec![NASTY.to_owned()],
        parts: vec![NASTY.to_owned()],
    }
}

/// Every state in which the first page has a text from outside.
fn states() -> Vec<(&'static str, Now)> {
    let words = || text(NASTY);
    let in_line = Now::InLine {
        words: words(),
        before: 0,
    };
    let ready = Now::Ready {
        words: words(),
        trying: trying(),
        unsure: unsure(),
    };
    let own = Now::Own {
        words: Some(words()),
    };
    let look_at = Label::new(NASTY).unwrap();
    let already = Now::NotBuilt {
        words: words(),
        no: No::Already { look_at },
    };
    vec![
        ("in line", in_line),
        ("it waits", Now::Waits { words: words() }),
        ("ready", ready),
        ("their app", own),
        (
            "again",
            Now::Again {
                words: words(),
                card: Some(nasty_card()),
            },
        ),
        ("over", Now::Over { words: words() }),
        ("out of date", Now::OutOfDate { words: words() }),
        ("already", already),
    ]
}

/// The apps and the earlier wishes below it.
fn lists() -> Page {
    Page {
        now: Now::Normal,
        apps: vec![App {
            version: wish("steps"),
            words: Some(text(NASTY)),
            is: Choice::Possible,
        }],
        earlier: vec![Earlier {
            wish: version("notes"),
            words: text(NASTY),
            became: Became::NotKept,
        }],
        not_here: None,
    }
}

/// The questions, and what a form that did not work gets.
fn answers() -> Vec<(&'static str, ManagePage<'static>)> {
    let (id, words, typed) = (&version("steps"), &text(NASTY), NASTY);
    let yes = Shows::Yes {
        words,
        trying: &trying(),
        unsure: &unsure(),
        problem: None,
    };
    let card = &nasty_card();
    let no = Shows::No {
        wish: id,
        words,
        card: Some((1, card)),
        problem: None,
    };
    let not_sent = Shows::NotSent {
        typed,
        why: NotSent::NoAnswer,
    };
    let not_here = Shows::NotHere {
        typed,
        why: NotHere::OldVersion,
    };
    let ends = Shows::EndsTheWish {
        wish: id,
        is_tried: true,
        words,
        to: &AppVersion::Main,
    };
    vec![
        ("yes?", made(&yes)),
        ("no?", made(&no)),
        ("one at a time", made(&Shows::OneAtATime { typed })),
        ("not here", made(&not_here)),
        ("not sent", made(&not_sent)),
        ("signed out", made(&Shows::SignedOut { typed })),
        ("no session", made(&Shows::NoAnswer { typed })),
        ("no AI", made(&Shows::NoAi { typed })),
        ("it ends", made(&ends)),
    ]
}

/// Every page with a text from outside.
fn pages() -> Vec<(&'static str, ManagePage<'static>)> {
    let mut pages = Vec::new();
    for (name, now) in states() {
        // Without an AI, the words of a wish stand in another place, and there is no form to ask again.
        if name != "again" {
            pages.push((name, made_without_ai(&first(&alone(now.clone())))));
        }
        pages.push((name, made(&first(&alone(now)))));
    }
    pages.push(("the lists", made(&first(&lists()))));
    pages.extend(answers());
    pages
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

/// Wherever a card stands: as a line, in the name of its link, in the question and in the form.
#[test]
fn a_card_is_text_on_every_page_that_has_it() {
    let mut pages = pages();
    pages.retain(|(name, _)| ["ready", "yes?", "no?", "again"].contains(name));
    // Two of them are there once more without an AI, and there the form for a wish is missing.
    for (name, page) in pages {
        let all = everything(&page.body);
        assert!(
            all.iter().any(|text| text.contains(NASTY_CARD)),
            "{name}: {}",
            page.body
        );
        // It leads nowhere, and is in no address.
        let is_address = |text: &&String| text.starts_with('/') || text.starts_with("http");
        let mut addresses = all.iter().filter(is_address);
        assert!(!addresses.any(|to| to.contains("lie")), "{name}");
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
        made(&Shows::NotHere {
            typed,
            why: NotHere::AnothersWish,
        }),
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
    let (reason, why) = (ForOwner::DoesNotStart, || SECRET.to_owned());
    let (words, trying) = (
        &text("Tick off steps."),
        &Trying {
            wish: version("steps"),
            until: school_time(),
            says: "It ticks two steps.".to_owned(),
            not_noticed: vec![],
            not_looked_at: vec![],
            cards: vec![],
            owner_checks: OwnerChecks::Passed,
        },
    );
    let unsure = &Unsure::default();
    let not_built = Now::NotBuilt {
        words: words.clone(),
        no: No::Owner { reason, why: why() },
    };
    let not_built = alone(not_built);
    let kind = "virtax: no answer";
    for problem in [
        Problem::Later { kind, why: why() },
        Problem::Owner { reason, why: why() },
    ] {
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
                card: None,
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
