//! What the run of the update hears, and the AI and the log after it.

use crate::site::*;
use serde_json::json;
use std::collections::BTreeSet;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::updates::Compared;
use yours_core::ports::versions::{CheckError, LastFailure, VisitError};
use yours_core::version::Verdict as Said;
use yours_updates::compare::{
    CompareInput, Comparison, Fault, Gap, Look, Reason, StepKey, Verdict,
};
use yours_updates::record::{PAGES_OF_THE_CHECK, compared};

/// Two steps on a page that is on our list, and a third one on a page of the wish.
fn stage_with_pages() -> Stage {
    let mut stage =
        stage(json!([{"open": "/"}, {"open": "/messages?of=me"}, {"open": "/kestrel"}]));
    stage.app.known_pages = BTreeSet::from(["/".to_owned(), "/messages".to_owned()]);
    for page in ["/", "/messages?of=me", "/kestrel"] {
        stage.all(&format!("GET {page}"), html("kestrel"));
    }
    stage
}

fn at(number: u16) -> Option<StepKey> {
    Some(key("check", number, "pupil-1"))
}

fn whole(overall: Verdict) -> Comparison {
    Comparison {
        steps: Default::default(),
        overall,
        unreached: BTreeSet::new(),
    }
}

fn failed(kind: Fault, step: Option<StepKey>) -> Comparison {
    whole(Verdict::Failed(Reason {
        kind,
        step,
        place: None,
    }))
}

fn unsure(kind: Gap, step: Option<StepKey>) -> Comparison {
    whole(Verdict::Unsure(Reason {
        kind,
        step,
        place: None,
    }))
}

fn why(input: &CompareInput, comparison: &Comparison) -> String {
    match compared(input, comparison).unwrap().failure {
        Some(LastFailure::OtherTest { why }) => why,
        other => panic!("{other:?}"),
    }
}

/// The owner reads it, and nobody wrote a journey with our name for it.
#[test]
fn a_page_that_only_the_author_opened_is_said_in_words() {
    let mut stage = stage_with_pages();
    stage.author = Some(yours_testkit::build::person("pupil-3"));
    let input = stage.records();
    let its = key(PAGES_OF_THE_CHECK, 2, "pupil-3");
    assert!(input.steps.contains(&its));
    let why = why(&input, &failed(Fault::Content, Some(its)));
    let expected = "page 2 of the check as the wish's author sees it, on /messages: other content";
    assert_eq!(why, expected);
}

/// Only a verdict about the version may cost it a try, and nothing unknown may pass.
#[test]
fn what_each_verdict_means_for_the_version() {
    let input = stage_with_pages().records();
    let says = |comparison: &Comparison| {
        let Compared {
            verdict, failure, ..
        } = compared(&input, comparison).unwrap();
        (verdict, failure.is_some())
    };
    assert_eq!(says(&whole(Verdict::Same)), (Said::Passed, false));
    for kind in [Look::LooksDifferent, Look::Noise, Look::ReadInPieces] {
        let person = Verdict::NeedsPerson(Reason {
            kind,
            step: at(1),
            place: None,
        });
        assert_eq!(says(&whole(person)), (Said::LooksDifferent, false));
    }
    for kind in [
        Gap::CheckUnknown,
        Gap::NothingToCompare,
        Gap::MissingStep,
        Gap::CutOffRun,
        Gap::MissingRun,
        Gap::ControlsDiffer,
        Gap::TooMuch,
        Gap::Unreadable,
        Gap::NotShown,
        Gap::NoAnswer,
    ] {
        // With a place, the run would count it, and a version could fail for a hiccup of another world.
        assert_eq!(
            says(&unsure(kind, at(1))),
            (Said::Unsure, false),
            "{kind:?}"
        );
    }
    assert_eq!(
        says(&unsure(Gap::SilentVersion, at(1))),
        (Said::Unsure, true)
    );
    assert_eq!(says(&failed(Fault::Saves, at(1))), (Said::Failed, true));
    assert_eq!(
        says(&failed(Fault::CheckFailed, None)),
        (Said::Failed, true)
    );
}

/// Testing again would not help, and people would lose a good version because of our mistake.
#[test]
fn our_own_wrong_list_is_our_own_failure() {
    let input = stage_with_pages().records();
    for kind in [Gap::BadRenames, Gap::BadSelector] {
        let ends = compared(&input, &unsure(kind, None));
        assert!(
            matches!(ends, Err(CheckError::Visit(VisitError::Store(_)))),
            "{ends:?}"
        );
    }
}

/// The next try can only repair what it is told.
#[test]
fn a_failure_says_what_and_where() {
    let input = stage_with_pages().records();
    let faults = [
        Fault::CheckFailed,
        Fault::Headers,
        Fault::Styles,
        Fault::Content,
        Fault::Names,
        Fault::Reads,
        Fault::Saves,
        Fault::Status,
        Fault::Way,
        Fault::TooMuch,
        Fault::Unreadable,
        Fault::NotShown,
    ];
    let words: BTreeSet<_> = faults
        .iter()
        .map(|fault| why(&input, &failed(*fault, at(2))))
        .collect();
    assert_eq!(words.len(), faults.len(), "{words:?}");
    for words in &words {
        assert!(
            words.contains("check") && words.contains("step 2"),
            "{words}"
        );
        assert!(
            words.contains("/messages") && !words.contains("of=me"),
            "{words}"
        );
    }
    let no_step = why(&input, &failed(Fault::Saves, None));
    assert!(!no_step.contains("step 2"), "{no_step}");
    // Which part of the page, as numbers.
    let mut with_place = failed(Fault::Content, at(2));
    if let Verdict::Failed(reason) = &mut with_place.overall {
        reason.place = Some("nav, node 7".to_owned());
    }
    assert!(why(&input, &with_place).contains("nav, node 7"));
}

/// The run compares the places of two rounds. A version that is silent in another place of its own each time
/// would never fail if it could choose the words.
#[test]
fn the_same_silence_has_the_same_place_in_the_next_round() {
    let round = |to: &str| {
        let stage = stage_with_pages();
        stage.at(B_PLUS, "GET /messages?of=me", redirect(303, to));
        stage.at(
            B_PLUS,
            &format!("GET {to}"),
            fails(DialError::NoAnswer { why: to.to_owned() }),
        );
        stage.records()
    };
    let (first, second) = (round("/one"), round("/other"));
    assert_ne!(
        step(&first.b_plus, 2).address,
        step(&second.b_plus, 2).address
    );
    let silent = |step| unsure(Gap::SilentVersion, at(step));
    let place = why(&first, &silent(2));
    assert!(place.contains("/messages"), "{place}");
    assert_eq!(place, why(&second, &silent(2)));
    assert_ne!(place, why(&second, &silent(1)));
    let elsewhere = unsure(Gap::SilentVersion, Some(key("more", 2, "pupil-1")));
    let elsewhere = why(&second, &elsewhere);
    assert_ne!(place, elsewhere);
    assert!(elsewhere.contains("more"), "{elsewhere}");
}

/// Otherwise the next try would look at the wrong page, and the tested version would choose which one.
#[test]
fn the_page_is_the_one_of_the_accepted_version() {
    let stage = stage_with_pages();
    stage.at(B_PLUS, "GET /", redirect(303, "/messages"));
    stage.all("GET /messages", html(""));
    let input = stage.records();
    assert_eq!(step(&input.b_plus, 1).address, "/messages");
    let place = why(&input, &failed(Fault::Content, at(1)));
    assert!(!place.contains("/messages"), "{place}");
}

/// What a page or a person says goes to nobody. The address of a page that is not on our list is a text of
/// the version, too.
#[test]
fn nobodys_words_get_out() {
    let mut stage = stage_with_pages();
    let input = stage.records();
    for comparison in [
        failed(Fault::Content, at(3)),
        unsure(Gap::SilentVersion, at(3)),
    ] {
        let place = why(&input, &comparison);
        assert!(
            place.contains("step 3") && !place.contains("kestrel"),
            "{place}"
        );
    }
    let typed = json!({"label": "Note", "value": "kestrel"});
    let twice = json!({"submit": {"form": {"label": "Save"}, "fields": [typed, typed]}});
    stage.check = check(&[("pupil-1", json!([{"open": "/kestrel"}, twice]))]);
    let form = "<form method=\"post\"><label>Note <input name=\"kestrel\"></label><button>Save</button></form>";
    stage.all("GET /kestrel", html(form));
    let error = stage.tries().unwrap_err();
    assert!(!format!("{error} {error:?}").contains("kestrel"), "{error}");
}

/// Everything together: what was played goes into the comparison, and what it says comes out.
#[test]
fn the_comparison_judges_what_was_recorded() {
    fn judge(input: &CompareInput) -> Comparison {
        if text(step(&input.b_plus, 3)) == text(step(&input.b, 3)) {
            whole(Verdict::Same)
        } else {
            failed(Fault::Content, input.steps.last().cloned())
        }
    }
    let mut stage = stage_with_pages();
    stage.compare = judge;
    let passed = Compared {
        verdict: Said::Passed,
        failure: None,
        differs: None,
        not_seen: Default::default(),
    };
    assert_eq!(stage.compares(), Ok(passed));
    stage.at(B_PLUS, "GET /kestrel", html("something else"));
    let Ok(Compared {
        verdict: Said::Failed,
        failure: Some(_),
        ..
    }) = stage.compares()
    else {
        panic!("another page has to fail");
    };
    let full = StoreError::Failed {
        why: "the disk is full".to_owned(),
    };
    stage.at(A, "GET /", fails(full.clone()));
    assert_eq!(stage.compares(), Err(CheckError::Visit(full.into())));
}
