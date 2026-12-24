//! When the AI is asked, and what it hears.

use crate::apply::Files;
use crate::stage::{HOME, NOTES, NOTHING, Stage, Story, files};
use serde_json::json;
use yours_core::formats::check::{Failure, FailureReason, Observed, StepKind};
use yours_core::formats::{FormatOne, Route};
use yours_core::ports::updates::{How, NoBuild, TryOrder};
use yours_core::ports::versions::{LastFailure, RebuildError, RebuildOrder};
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_testkit::build::{release, version, wish};

/// The one question of this try. What the AI answered to it is the build.
fn asked_once(stage: &Stage, order: &TryOrder) -> RebuildOrder {
    let made = stage.good(order);
    assert_eq!(made.how, How::Rebuilt);
    let answer = stage.answer(order.number);
    assert_eq!(made.build.change, answer.change);
    assert_eq!(made.build.made_by, answer.made_by);
    let mut asked = stage.asked();
    assert_eq!(asked.len(), 1);
    asked.remove(0)
}

/// Even if the change fits: in tries 2 and 3 something was wrong with it, and in try 1 nobody can know
/// without the app that it was built on.
#[test]
fn the_ai_is_asked_in_tries_2_and_3_and_without_the_old_parent() {
    let stage = Stage::new(&Story::fits());
    let without = TryOrder {
        old_parent: None,
        ..stage.order(1)
    };
    assert_eq!(asked_once(&stage, &without).try_number, 1);
    for number in [2, 3] {
        let stage = Stage::new(&Story::fits());
        let order = stage.order(number);
        assert_eq!(asked_once(&stage, &order).try_number, number);
    }
}

/// One for each reason. `merge/tests.rs` has more.
fn misfits() -> Vec<(&'static str, Story)> {
    let fits = Story::fits;
    let page = |text: &str| files(&[(HOME, text)]);
    let many_lines = "line\n".repeat(2_000);
    let long = |first: &str| page(&format!("{first}{many_lines}"));
    vec![
        ("both changed the same place", Story::does_not_fit()),
        (
            "the release deleted the page",
            Story {
                new: Files::new(),
                ..fits()
            },
        ),
        (
            "both made a page with this name",
            Story {
                new: files(&[(HOME, "Welcome\n"), (NOTES, "The notes of the release\n")]),
                ..fits()
            },
        ),
        // The real `Rebuild` would refuse this app, see the last test here. The fake answers all the same.
        (
            "the page has other line ends",
            Story {
                new: page("Home\r\nHello\r\nTasks\r\nHelp\r\nBye\r\n"),
                ..fits()
            },
        ),
        (
            "the page has too many lines",
            Story {
                old: long("Home\nHello\n"),
                wish: long("Home\nMy notes\nHello\n"),
                new: long("Home\nHello\n"),
                ..fits()
            },
        ),
        (
            "the machine has another page than the build",
            Story {
                hidden: files(&[(NOTES, "hostile\n")]),
                ..fits()
            },
        ),
        (
            "the release moved the same line as the wish, so no block is left",
            Story {
                old: page("Home\nTasks\nHelp\nBye\n"),
                wish: page("Tasks\nHelp\nBye\nHome\n"),
                new: page("Tasks\nHelp\nBye\nHome\n"),
                ..fits()
            },
        ),
    ]
}

/// None of the old files is in the new version then.
#[test]
fn a_change_that_does_not_fit_asks_once_in_the_same_try() {
    for (what, story) in misfits() {
        eprintln!("{what}");
        let stage = Stage::new(&story);
        let asked = asked_once(&stage, &stage.order(1));
        // The old change was right for the old release, and the prompt reads it like that.
        assert_eq!((asked.try_number, asked.last_failure), (1, None));
    }
}

#[test]
fn the_ai_hears_the_wish_the_old_change_and_what_failed() {
    let stands = |story: Story, new_parent: AppVersion| {
        let failures = [
            None,
            Some(LastFailure::NotUsable {
                why: "Block 2 does not fit.".to_owned(),
            }),
            // All that is left of a failure whose page nobody may name.
            Some(LastFailure::OtherTest {
                why: "its own check failed: ExpectationFailed".to_owned(),
            }),
        ];
        for (number, last_failure) in (1..).zip(failures) {
            let stage = Stage::new(&story);
            let order = TryOrder {
                last_failure: last_failure.clone(),
                ..stage.order(number)
            };
            let names = json!({ "links": ["My notes"], "headings": ["Notes"], "labels": [], "records": [] });
            let expected = RebuildOrder {
                // The row of this one names the family, and the new version has no row yet.
                version: version("notes"),
                new_parent: new_parent.clone(),
                release: release("release-2"),
                words: Text::new("Let me keep notes.").unwrap(),
                old_change: stage.old.build.as_ref().unwrap().change.clone(),
                names: serde_json::from_value(names).unwrap(),
                try_number: number,
                last_failure,
            };
            assert_eq!(asked_once(&stage, &order), expected);
        }
    };
    stands(Story::does_not_fit(), AppVersion::Main);
    stands(Story::does_not_fit().on_a_wish(), wish("top-again"));
}

/// What the AI hears about a check that failed at this address, with this text on the page.
fn heard(path: &str, text: &str) -> Failure {
    let stage = Stage::new(&Story::fits());
    let failure = failure(path, text);
    let order = TryOrder {
        last_failure: Some(LastFailure::CheckFailed(failure)),
        ..stage.order(2)
    };
    match asked_once(&stage, &order).last_failure {
        Some(LastFailure::CheckFailed(heard)) => heard,
        other => panic!("{other:?}"),
    }
}

fn failure(path: &str, text: &str) -> Failure {
    Failure {
        version: FormatOne,
        scene: 2.try_into().unwrap(),
        step: 5.try_into().unwrap(),
        operation: StepKind::ExpectText,
        reason: FailureReason::ExpectationFailed,
        observed: Observed {
            path: Route::new(path).unwrap(),
            status: Some(200.try_into().unwrap()),
            text: text.to_owned(),
            truncated: false,
        },
    }
}

/// The checks run in a copy of the live data, so a page and the query of its address can be about a real
/// person. The run takes both out too: one mistake must not be enough.
#[test]
fn no_text_of_a_page_reaches_the_ai() {
    let real = heard("/notes?of=pupil-7&day=2", "Ana wrote three notes");
    let says = &real.observed.text;
    assert!(!says.trim().is_empty(), "the page would seem to be empty");
    let words = ["Ana", "wrote", "three"];
    assert!(!words.iter().any(|word| says.contains(word)), "{says:?}");
    // The step, the reason, the page and its status stay.
    assert_eq!(real, failure("/notes", says));

    // Without a text, without a page, with a sentence in its place: the AI hears the same.
    for text in ["", "Ben", "What the page showed is not said here."] {
        assert_eq!(heard("/notes", text), real, "{text:?}");
    }
    assert_eq!(heard("/", ""), failure("/", says));
    assert_eq!(heard("/?of=pupil-7", ""), failure("/", says));
}

/// `Rebuild` says it before it pays for a question, and names the file. The owner has to read that.
#[test]
fn a_new_app_with_other_line_ends_costs_a_try_and_says_why() {
    let mut story = Story::does_not_fit();
    let other = files(&[("pages/other.php", "one\r\ntwo\r\n")]);
    story.new.extend(other);
    let why = "pages/other.php is not UTF-8 text with LF line ends.".to_owned();
    for number in 1..=3 {
        let stage = Stage::new(&story);
        let order = stage.order(number);
        let (id, rebuild) = (&stage.old.id, &stage.outside.rebuild);
        let refused = RebuildError::NotUsable { why: why.clone() };
        rebuild.answer(id, number, Err(refused));
        let not_usable = NoBuild::NotUsable { why: why.clone() };
        assert_eq!(stage.tries(&order), Err(not_usable));
        assert_eq!(stage.left(), NOTHING);
        assert_eq!(stage.asked().len(), 1);
    }
}
