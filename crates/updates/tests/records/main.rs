//! Does a new version still find what its people saved with the old one (spec 05, "Extras of real
//! people")?
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod stage;

use stage::{App, FAMILY, PERSON, Stage, asks, html_of, no_answer, page};
use yours_core::formats::release::{OperationKind, OperationName};
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, Observation, VisitError};
use yours_core::version::Verdict::{self, Failed, Passed, Unsure};
use yours_testkit::answers::html;
use yours_testkit::live::{LiveCall, LiveFault};

fn verdict(stage: &Stage) -> Verdict {
    stage.are_found().unwrap()
}

/// Somebody without any has nothing to lose. Other people's records, and those of another wish, are not
/// theirs.
#[test]
fn without_records_no_page_is_opened() {
    let stage = Stage::new(&[], &[], asks(&["a"]), asks(&[]));
    assert_eq!(verdict(&stage), Passed);
    assert_eq!(stage.app.asked().len(), 0);
}

#[test]
fn all_are_found_also_elsewhere_and_in_another_order() {
    let old = App::new([
        ("/", page(&["a", "b"], &["/more"])),
        ("/more", page(&["c"], &[])),
    ]);
    let new = App::new([
        ("/", page(&[], &["/list", "/last"])),
        ("/list", page(&["c", "b"], &[])),
        ("/last", page(&["not-there", "a", "a"], &[])),
    ]);
    let stage = Stage::new(&["a", "b", "c"], &["a", "b", "c"], old, new);
    assert_eq!(verdict(&stage), Passed);
    let asked = stage.app.asked();
    assert!(asked.iter().all(|asked| asked.person.as_str() == PERSON));
}

#[test]
fn one_that_the_new_version_does_not_ask_for_is_lost() {
    let stage = Stage::new(&["a", "b"], &["a", "b"], asks(&["a", "b"]), asks(&["a"]));
    assert_eq!(verdict(&stage), Failed);
}

/// The database change of the release lost it, say.
#[test]
fn one_that_is_no_longer_stored_is_lost_whoever_asks_for_it() {
    let stage = Stage::new(&["a", "b"], &["a"], asks(&["a", "b"]), asks(&["a", "b"]));
    assert_eq!(verdict(&stage), Failed);
}

/// The version writes the page, and our data service writes the list of what it asked for.
#[test]
fn what_a_page_says_about_a_record_does_not_count() {
    let says = format!("<p>{FAMILY} a: done. I have found a.</p>");
    let new = App::new([("/", Ok(html(200, &says)))]);
    let stage = Stage::new(&["a"], &["a"], asks(&["a"]), new);
    assert_eq!(verdict(&stage), Failed);
}

#[test]
fn only_an_answer_about_this_record_on_a_page_that_works_counts() {
    let with = |status: u16, change: fn(&mut yours_core::ports::versions::DataOperation)| {
        let mut answer = page(&["a"], &[]).unwrap();
        answer.page.status = status;
        change(&mut answer.operations[0]);
        App::new([("/", Ok(answer))])
    };
    let wrong = [
        with(200, |operation| operation.allowed = false),
        with(200, |operation| {
            *operation = yours_testkit::answers::asks_for("another-wish", "a");
        }),
        with(200, |operation| {
            operation.operation = OperationName::new("extras.put").unwrap();
            operation.kind = OperationKind::Write;
        }),
        with(500, |_| {}),
        with(302, |_| {}),
    ];
    for (number, new) in wrong.into_iter().enumerate() {
        let stage = Stage::new(&["a"], &["a"], asks(&["a"]), new);
        assert_eq!(verdict(&stage), Failed, "case {number}");
    }
    let stage = Stage::new(&["a"], &["a"], asks(&["a"]), with(200, |_| {}));
    assert_eq!(verdict(&stage), Passed);
}

/// They could not see it before either.
#[test]
fn one_that_the_old_version_does_not_find_is_not_missed() {
    let stage = Stage::new(&["a", "b"], &["a"], asks(&["a"]), asks(&["a"]));
    assert_eq!(verdict(&stage), Passed);
}

/// Last week's ticks, say. Nothing can be lost that nobody sees.
#[test]
fn an_old_version_that_shows_none_of_them_holds_up_nobody() {
    let stage = Stage::new(&["a", "b"], &["a", "b"], asks(&[]), asks(&[]));
    assert_eq!(verdict(&stage), Passed);
    let silent = App::new([("/", Err(no_answer()))]);
    let stage = Stage::new(&["a", "b"], &["a", "b"], asks(&[]), silent);
    assert_eq!(verdict(&stage), Passed, "whatever the new one does");
}

/// `a` first, and then a page that gives no answer.
fn silent_after(keys: &[&str]) -> App {
    App::new([
        ("/", page(keys, &["/silent"])),
        ("/silent", Err(no_answer())),
    ])
}

#[test]
fn what_we_did_not_see_is_unsure_unless_the_rest_decides_it() {
    let cases = [
        (
            "the new one before it",
            asks(&["a", "b"]),
            silent_after(&["a"]),
            Unsure,
        ),
        (
            "the new one after all",
            asks(&["a"]),
            silent_after(&["a"]),
            Passed,
        ),
        (
            "the old one before any",
            silent_after(&[]),
            asks(&["a"]),
            Unsure,
        ),
        (
            "the old one, none lost yet",
            silent_after(&["a"]),
            asks(&["a"]),
            Unsure,
        ),
        (
            "the old one, one is lost",
            silent_after(&["a"]),
            asks(&["b"]),
            Failed,
        ),
        ("both", silent_after(&["a"]), silent_after(&["b"]), Unsure),
    ];
    for (name, old, new, expected) in cases {
        let stage = Stage::new(&["a", "b"], &["a", "b"], old, new);
        assert_eq!(verdict(&stage), expected, "{name}");
    }
}

/// Every month links to the next one. The list has these records, and month 5 has one.
fn endless(on_the_list: &[&str], in_month_5: &[&str]) -> App {
    let months = (0..300).map(|month| {
        let next = format!("/calendar?month={}", month + 1);
        let keys = if month == 5 { in_month_5 } else { &[] };
        (format!("/calendar?month={month}"), page(keys, &[&next]))
    });
    let links = ["/list", "/calendar?month=0"];
    let first = [
        ("/".to_owned(), page(&[], &links)),
        ("/list".to_owned(), page(on_the_list, &[])),
    ];
    App::new(first.into_iter().chain(months))
}

/// Nobody ever sees all of such an app. If the old version has shown every record before that, it can't show another one
/// further on. What the new version doesn't show is still not found, and nobody calls that a pass.
#[test]
fn an_old_version_that_has_shown_every_record_needs_no_other_page() {
    for (old, new, expected) in [
        (["a", "b"].as_slice(), ["a", "b"].as_slice(), Passed),
        (&["a", "b"], &["a"], Unsure),
        (&["a", "b"], &[], Unsure),
        // The other one could stand further on in the old version.
        (&["a"], &["a"], Unsure),
    ] {
        let (old_app, new_app) = (endless(old, &[]), endless(new, &[]));
        let stage = Stage::new(&["a", "b"], &["a", "b"], old_app, new_app);
        assert_eq!(verdict(&stage), expected, "{old:?} {new:?}");
    }
    // We have seen all of this new version, so it is lost.
    let stage = Stage::new(
        &["a", "b"],
        &["a", "b"],
        endless(&["a", "b"], &[]),
        asks(&["a"]),
    );
    assert_eq!(verdict(&stage), Failed);
}

/// With the owner's word for it, the look comes to its end. The price: a record in a month further on is not looked for.
#[test]
fn a_page_that_the_owner_calls_endless_holds_up_nobody() {
    let look = |old, new| {
        let stage = Stage::new(&["a", "b"], &["a", "b"], old, new);
        verdict(&stage.named_endless("/calendar"))
    };
    assert_eq!(look(endless(&["a"], &[]), endless(&["a"], &[])), Passed);
    assert_eq!(look(endless(&["a"], &[]), endless(&[], &[])), Failed);
    assert_eq!(look(endless(&["a"], &["b"]), endless(&["a"], &[])), Passed);
}

fn broken(status: u16) -> Result<Observation, VisitError> {
    Ok(html(status, "We could not load this page"))
}

/// The next try has to hear of it, so this is no "we don't know".
#[test]
fn records_behind_a_page_that_breaks_both_times_are_lost() {
    for status in [502, 503, 504] {
        let new = App::new([("/", page(&["a"], &["/list"])), ("/list", broken(status))]);
        let stage = Stage::new(&["a", "b"], &["a", "b"], asks(&["a", "b"]), new);
        assert_eq!(verdict(&stage), Failed, "{status}");
    }
}

#[test]
fn an_old_version_with_a_page_that_breaks_both_times_was_seen() {
    let old = || App::new([("/", page(&["a"], &["/x"])), ("/x", broken(502))]);
    let stage = Stage::new(&["a"], &["a"], old(), asks(&["a"]));
    assert_eq!(verdict(&stage), Passed);
    let stage = Stage::new(&["a"], &["a"], old(), asks(&[]));
    assert_eq!(verdict(&stage), Failed, "and what it finds can be lost");
}

/// The old version may have shown records there, so nobody knows whether the new one has lost them.
#[test]
fn a_page_of_the_old_version_that_breaks_both_times_hides_no_loss() {
    let old = App::new([("/", broken(502))]);
    let stage = Stage::new(&["a"], &["a"], old, asks(&[]));
    assert_eq!(verdict(&stage), Unsure);
    let old = App::new([("/", page(&["a"], &["/list"])), ("/list", broken(502))]);
    let stage = Stage::new(&["a", "b"], &["a", "b"], old, asks(&["a"]));
    assert_eq!(verdict(&stage), Unsure);
}

/// The first error can be our own silence.
#[test]
fn what_the_second_look_finds_counts() {
    for (list, expected) in [(["b"].as_slice(), Passed), (&[], Failed)] {
        let new = App::new([("/", page(&["a"], &["/list"])), ("/list", page(list, &[]))]);
        let new = new.at_first("/list", broken(502));
        let stage = Stage::new(&["a", "b"], &["a", "b"], asks(&["a", "b"]), new);
        assert_eq!(verdict(&stage), expected, "it finds {list:?}");
    }
}

#[test]
fn an_error_at_another_address_the_second_time_proves_nothing() {
    // `/later` is only there in the second look.
    let new = App::new([
        ("/", page(&["a"], &["/list", "/later"])),
        ("/list", page(&[], &[])),
        ("/later", broken(502)),
    ])
    .at_first("/", page(&["a"], &["/list"]))
    .at_first("/list", broken(502));
    let stage = Stage::new(&["a", "b"], &["a", "b"], asks(&["a", "b"]), new);
    assert_eq!(verdict(&stage), Unsure);
}

/// The person would see nothing there. So such a page hides no answer, and finds nothing.
#[test]
fn a_page_that_nobody_would_see_counts_as_seen() {
    let not_shown = || VisitError::NotShown {
        why: "a header does not fit".to_owned(),
    };
    let mut too_much = page(&["a"], &[]).unwrap();
    too_much.page.body = html_of(&"<div>".repeat(5000));
    let answers = [
        Err(not_shown()),
        Err(DialError::TooLarge.into()),
        Ok(too_much),
    ];
    for answer in answers {
        let hides = || App::new([("/", page(&[], &["/x"])), ("/x", answer.clone())]);
        let stage = Stage::new(&["a"], &["a"], asks(&["a"]), hides());
        assert_eq!(verdict(&stage), Failed, "in the new version: {answer:?}");
        let stage = Stage::new(&["a"], &["a"], hides(), asks(&[]));
        assert_eq!(verdict(&stage), Passed, "in the old version: {answer:?}");
    }
}

#[test]
fn a_failure_of_our_own_is_an_error() {
    let why = || "planned".to_owned();
    let stage = Stage::new(&["a"], &["a"], asks(&["a"]), asks(&["a"]));
    stage.live.faults.next(LiveCall::Record, LiveFault::Fails);
    let ended = stage.are_found();
    let is_store = |ended: &Result<Verdict, CheckError>| {
        matches!(ended, Err(CheckError::Visit(VisitError::Store(_))))
    };
    assert!(is_store(&ended), "the old store: {ended:?}");
    let ended = stage.without_the_new_store().are_found();
    assert!(is_store(&ended), "the new store: {ended:?}");

    let failures = [
        VisitError::NotATest,
        DialError::NotReached { why: why() }.into(),
        StoreError::Failed { why: why() }.into(),
    ];
    for failure in failures {
        let fails = || App::new([("/", page(&["a"], &["/x"])), ("/x", Err(failure.clone()))]);
        for (old, new) in [(fails(), asks(&["a", "b"])), (asks(&["a", "b"]), fails())] {
            let stage = Stage::new(&["a", "b"], &["a", "b"], old, new);
            assert_eq!(stage.are_found(), Err(CheckError::Visit(failure.clone())));
        }
    }
}

/// A month that the calendar names first, and another page later.
#[test]
fn a_version_with_another_menu_loses_nothing() {
    let app = |menu: [&str; 2]| {
        let months = (0..9).map(|month| {
            let next = format!("/calendar?month={}", month + 1);
            let keys: &[&str] = if month == 2 { &["b"] } else { &[] };
            (format!("/calendar?month={month}"), page(keys, &[&next]))
        });
        let first = [
            ("/".to_owned(), page(&["a"], &menu)),
            ("/project".to_owned(), page(&[], &["/calendar?month=1"])),
        ];
        App::new(first.into_iter().chain(months))
    };
    let old = app(["/project", "/calendar?month=0"]);
    let new = app(["/calendar?month=0", "/project"]);
    let stage = Stage::new(&["a", "b"], &["a", "b"], old, new).named_endless("/calendar");
    assert_eq!(verdict(&stage), Passed);
}
