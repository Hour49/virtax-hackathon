//! What we say in the frame in place of the app.

use crate::browser::{NASTY, all, assert_harmless, text};
use control::frame::Pages;
use control::router::{GivenBack, OurPage, OurPages, Typed};
use yours_core::choice::Notice;

/// The line end at the start is the first thing that a browser drops from a text field.
const LONG: &str = "\n  first line\nsecond\tline  ";

fn typed() -> Typed {
    let fields = [
        ("text", LONG),
        ("title", "Grüße 👋"),
        (NASTY, NASTY),
        ("text", ""),
        ("text", "again"),
    ];
    Typed(
        fields
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .into(),
    )
}

/// Each page with the words that a person has to find in it, from spec 03 and `OurPage`.
fn pages(typed: Option<Typed>) -> Vec<(OurPage, &'static str)> {
    let must = typed.clone().unwrap_or(Typed(vec![]));
    let given_back = |why| OurPage::GivenBack {
        why,
        typed: must.clone(),
    };
    let failed = |offers_normal_app| OurPage::Failed {
        offers_normal_app,
        typed: typed.clone(),
    };
    vec![
        (
            OurPage::SignedOut {
                typed: typed.clone(),
            },
            "You are not signed in here any more",
        ),
        (
            OurPage::Starting {
                typed: typed.clone(),
            },
            "starting",
        ),
        (
            OurPage::Updating {
                typed: typed.clone(),
            },
            "One moment, we are updating",
        ),
        (failed(false), "could not be shown"),
        (failed(true), "normal app"),
        (
            OurPage::SaveUnknown {
                typed: must.clone(),
            },
            "We don't know whether this was saved. Please look before you send it again.",
        ),
        (
            OurPage::TooManySaves {
                typed: must.clone(),
            },
            "This version has saved too much today. Your last change was not saved.",
        ),
        (
            OurPage::NotInATrial {
                typed: must.clone(),
            },
            "This is only a trial Until you say yes, nothing is sent to others, and your own app stays as it is. If you keep \
             this version, please send it again after your yes.",
        ),
        (
            given_back(GivenBack::AppUpdated),
            "The app was updated, please check and send again.",
        ),
        (given_back(GivenBack::FormOver), "send it again"),
    ]
}

fn without_text() -> Vec<(OurPage, &'static str)> {
    let mut all = pages(None);
    all.push((OurPage::Refused, "not allowed"));
    all.push((OurPage::NotOpen, "This page is not open here"));
    all.push((OurPage::TooLarge, "too large"));
    all.push((OurPage::TooSlow, "too long to arrive"));
    all.push((OurPage::Moved, "Open again"));
    let notice = Notice::AppUpdated;
    let slow = |loads_again| OurPage::SlowData { loads_again };
    all.push((slow(true), "loads again by itself"));
    all.push((slow(false), "Please try again"));
    all.push((OurPage::AfterUpdate { notice }, "The app was updated."));
    all
}

fn html(page: &OurPage) -> String {
    let html = String::from_utf8(Pages.html(page)).unwrap();
    assert_ne!(html, "not built yet");
    html
}

#[test]
fn every_page_says_what_happened() {
    let all: Vec<_> = without_text();
    for (page, words) in &all {
        let html = html(page);
        assert!(text(&html).contains(words), "{page:?}: {html}");
        assert!(html.to_lowercase().starts_with("<!doctype html>"), "{html}");
        assert!(html.contains("lang=\"en\""), "{html}");
        let same = all.iter().filter(|(other, _)| self::html(other) == html);
        assert_eq!(same.count(), 1, "{page:?} looks like another page");
    }
    let without = OurPage::Failed {
        offers_normal_app: false,
        typed: None,
    };
    assert!(!text(&html(&without)).contains("normal app"));
}

/// A live run counts this page by its title, so nobody else may have the same one.
#[test]
fn the_page_about_slow_data_has_one_title_of_its_own() {
    let title = |page: &OurPage| {
        let html = html(page);
        let from = html.find("<h1>").unwrap() + 4;
        html[from..html.find("</h1>").unwrap()].to_owned()
    };
    let slow = |loads_again| OurPage::SlowData { loads_again };
    for page in [slow(true), slow(false)] {
        assert_eq!(title(&page), "This is taking longer than usual");
        // Nobody has saved anything, and nobody asked.
        assert!(!text(&html(&page)).contains("saved"));
    }
    assert!(!text(&html(&slow(false))).contains("by itself"));
    let others = without_text().into_iter();
    let others = others.filter(|(page, _)| !matches!(page, OurPage::SlowData { .. }));
    for (page, _) in others {
        assert_ne!(title(&page), title(&slow(true)), "{page:?}");
    }
}

/// Nothing was sent, or we know that we don't know. A page must not say more.
#[test]
fn only_the_pages_that_know_say_that_nothing_was_saved() {
    for (page, _) in pages(Some(typed())) {
        let says = text(&html(&page)).contains("Nothing was saved");
        let knows = !matches!(
            page,
            OurPage::SaveUnknown { .. }
                | OurPage::TooManySaves { .. }
                | OurPage::NotInATrial { .. }
        );
        assert_eq!(says, knows, "{page:?}");
    }
}

/// The router makes a page view that waits for its machine load itself again, and nothing else (`router/requests.rs`).
#[test]
fn only_the_page_that_loads_itself_again_says_so() {
    let says = |page: &OurPage| text(&html(page)).contains("looks again by itself");
    for (page, _) in without_text() {
        let loads_again = matches!(page, OurPage::Starting { typed: None });
        assert_eq!(says(&page), loads_again, "{page:?}");
    }
    for typed in [typed(), Typed(vec![])] {
        for (page, _) in pages(Some(typed)) {
            assert!(!says(&page), "{page:?}");
        }
    }
}

/// We don't have the text, and not every browser keeps it: Firefox forgets it, because our pages are `no-store`.
#[test]
fn a_save_that_was_not_read_says_so_and_promises_nothing_about_the_text() {
    for page in [OurPage::TooLarge, OurPage::TooSlow] {
        let html = html(&page);
        let text = text(&html).to_lowercase();
        assert!(text.contains("nothing was saved"), "{page:?}: {html}");
        let who_has_it =
            "if you go back, some browsers still have what you typed, and others don't.";
        assert!(text.contains(who_has_it), "{page:?}: {html}");
        assert!(!text.contains("usually"), "{page:?}: {html}");
        let next_time = "copy it before you send it again.";
        assert!(text.contains(next_time), "{page:?}: {html}");
    }
}

/// Names and values, in order, to the letter, in fields that a person can copy from.
#[test]
fn what_a_person_typed_is_given_back_to_the_letter() {
    for (page, _) in pages(Some(typed())) {
        let html = html(&page);
        let parsed = scraper::Html::parse_document(&html);
        let fields = crate::browser::selector("textarea[readonly][aria-label]");
        let given: Vec<_> = parsed
            .select(&fields)
            .map(|one| {
                let name = one.attr("aria-label").unwrap().to_owned();
                (name, one.text().collect::<String>())
            })
            .collect();
        assert_eq!(given, typed().0, "{page:?}");
        assert_harmless(&html);
    }
    for (page, _) in without_text() {
        assert!(all(&html(&page), "textarea", "name").is_empty(), "{page:?}");
    }
}

/// "Open again" opens a new page, and what stands here is gone then. Nobody may find that out too late.
#[test]
fn whoever_has_to_open_the_app_again_hears_to_copy_the_text_first() {
    let first = "Copy it before you press \"Open again\"";
    let pages = |typed: Typed| {
        let given_back = |why| OurPage::GivenBack {
            why,
            typed: typed.clone(),
        };
        let typed = Some(typed.clone());
        [
            given_back(GivenBack::AppUpdated),
            given_back(GivenBack::FormOver),
            OurPage::SignedOut { typed },
        ]
    };
    for page in pages(typed()) {
        let says = text(&html(&page));
        assert!(says.contains(first), "{page:?}: {says}");
    }
    // With nothing to copy, it would only be in the way.
    for page in pages(Typed(vec![])) {
        let says = text(&html(&page));
        assert!(!says.contains("Copy it"), "{page:?}: {says}");
    }
}

/// The same for the yes: it leads away from this page, and what stands here is gone then.
#[test]
fn whoever_has_to_say_yes_first_hears_to_copy_the_text_before() {
    let says = |typed| text(&html(&OurPage::NotInATrial { typed }));
    // With nothing to copy, it would only be in the way.
    assert!(!says(Typed(vec![])).contains("Copy it"));
    let with_text = says(typed());
    assert!(with_text.contains("Copy it before"), "{with_text}");
}

/// The bar of a trial has no "More" and no "The normal app", so the page can't send anybody there.
#[test]
fn our_page_in_a_trial_names_only_links_that_are_there() {
    let html = html(&OurPage::NotInATrial { typed: typed() });
    let says = text(&html);
    for name in ["\"More\"", "\"The normal app\""] {
        assert!(!says.contains(name), "{says}");
    }
    assert_eq!(all(&html, "a", "href"), ["/"]);
}

/// The page is on the app's address, where a form would go to the app without a form ID, and nothing in
/// the frame can move the tab.
#[test]
fn our_pages_in_the_frame_send_nothing_and_lead_nowhere_else() {
    for (page, _) in pages(Some(typed())).into_iter().chain(without_text()) {
        let html = html(&page);
        assert_harmless(&html);
        for what in ["form", "button", "input", "iframe", "link"] {
            assert!(all(&html, what, "name").is_empty(), "<{what}> in {html}");
        }
        for link in all(&html, "a", "href") {
            assert!(link.starts_with('/') && !link.starts_with("//"), "{link}");
        }
        assert!(
            !html.contains("url(") && !html.contains("@import"),
            "{html}"
        );
    }
}

/// The links are in our bar, and on a phone nobody sees them there at first.
#[test]
fn a_page_that_names_a_link_above_says_where_a_phone_has_it() {
    let mut named = 0;
    for (page, _) in pages(Some(typed())).into_iter().chain(without_text()) {
        let says = text(&html(&page));
        let names = ["\"Open again\"", "\"The normal app\""];
        let is_named = names.iter().any(|name| says.contains(name));
        let hint = says.contains("On a phone it is behind \"More\".");
        assert_eq!(hint, is_named, "{page:?}: {says}");
        named += usize::from(is_named);
    }
    assert!(named > 0);
}
