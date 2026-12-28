//! The version reads a list in smaller pieces, and nobody sees that on a page. So the owner hears it at the pair, or at the
//! line of a step that was left out (spec 05, "Side by side").

use super::{asks_about, at, differs, stage_with_pages};
use crate::site::*;
use serde_json::json;
use yours_core::ids::ClassId;
use yours_core::ports::kept_pages::Differs;
use yours_core::ports::versions::DataOperation;
use yours_core::version::Verdict as Said;
use yours_updates::compare::Look::{self, LooksDifferent, Noise, ReadInPieces};
use yours_updates::compare::{Comparison, NoPage, Reason, Verdict, compare};

/// Nobody finds out whether the page looks different too, so the line must not say that it does, or that it doesn't.
const IT_READS: &str = ": it reads a list in smaller pieces, and it may look different too";

/// A person has to look at the first steps, for these reasons. All others are the same.
fn asks(reasons: &[Look]) -> Comparison {
    let mut comparison = asks_about([]);
    for (number, kind) in (1..).zip(reasons) {
        let reason = Reason {
            kind: *kind,
            step: Some(at(number)),
            place: None,
        };
        let step = comparison.steps.get_mut(&at(number)).unwrap();
        *step = Verdict::NeedsPerson(reason);
    }
    comparison.overall = comparison.steps.values().max().cloned().unwrap();
    comparison
}

/// Which pairs say it, and what is said for all steps together.
fn says(differs: &Differs) -> (Vec<bool>, bool) {
    let pairs = differs.pairs.iter().map(|pair| pair.in_pieces);
    (pairs.collect(), differs.in_pieces)
}

#[test]
fn a_pair_says_that_a_list_is_read_in_pieces_and_no_other_pair_does() {
    let input = stage_with_pages().records();
    for (reasons, pairs, any) in [
        (
            [LooksDifferent, ReadInPieces, Noise],
            [false, true, false],
            true,
        ),
        (
            [ReadInPieces, Noise, ReadInPieces],
            [true, false, true],
            true,
        ),
        ([LooksDifferent, Noise, LooksDifferent], [false; 3], false),
    ] {
        let differs = differs(&input, &asks(&reasons));
        assert_eq!(says(&differs), (pairs.to_vec(), any), "{reasons:?}");
        assert!(differs.left_out.is_empty(), "{:?}", differs.left_out);
    }
}

/// The same two pages are there once, and the yes counts for every step that has them.
#[test]
fn a_pair_says_it_too_if_only_another_step_with_its_pages_reads_in_pieces() {
    let stage = stage(json!([{"open": "/"}, {"open": "/messages"}, {"open": "/"}]));
    for (world, name) in NAMES.iter().enumerate() {
        for page in ["/", "/messages"] {
            stage.at(world, &format!("GET {page}"), html(name));
        }
    }
    let input = stage.records();
    for (reasons, pairs) in [
        ([ReadInPieces, Noise, Noise], [true, false]),
        // The third step has no pair of its own, and the last pair is another one.
        ([Noise, Noise, ReadInPieces], [true, false]),
        ([Noise, ReadInPieces, Noise], [false, true]),
    ] {
        let differs = differs(&input, &asks(&reasons));
        assert_eq!(says(&differs), (pairs.to_vec(), true), "{reasons:?}");
    }
}

/// The owner doesn't see these pages at all, and a yes counts for them too.
#[test]
fn a_step_that_was_left_out_says_it_at_its_own_line() {
    let mut input = stage_with_pages().records();
    // There is no room for the last two.
    let mut reasons = [LooksDifferent; 6];
    reasons[4] = ReadInPieces;
    let no_room = differs(&input, &asks(&reasons));
    let fifth = format!("journey check, step 5{IT_READS}");
    assert_eq!(no_room.left_out, [&fifth, "journey check, step 6"]);
    assert_eq!(says(&no_room), (vec![false; 4], true));
    // The page of the first one can't be shown.
    let step = input.b_plus.steps.get_mut(&at(1)).unwrap();
    step.page = Err(NoPage::NotShown);
    let not_shown = differs(&input, &asks(&[ReadInPieces, LooksDifferent]));
    let first = format!("journey check, step 1, on /{IT_READS}");
    assert_eq!(not_shown.left_out, [first]);
    assert_eq!(says(&not_shown), (vec![false], true));
}

/// From what our data service wrote down to what the owner gets. The wish has asked for all tasks, and the version asks for
/// those of each class.
#[test]
fn the_owner_hears_it_whether_the_page_looks_different_or_not() {
    let tasks = |classes: &[&str]| DataOperation {
        classes: classes
            .iter()
            .map(|id| ClassId::new(*id).unwrap())
            .collect(),
        ..operation("assignments.list")
    };
    for (shows, looks_the_same) in [("Two are late", true), ("Two tasks are late", false)] {
        let mut stage = stage(json!([{ "open": "/" }]));
        stage.compare = compare;
        stage.all("GET /", html("<h1>Home</h1>"));
        let page = |late: &str| html(&format!("<h1>Home</h1><p>{late}</p>"));
        let whole = page("Two are late").with_operations(vec![tasks(&[])]);
        let pieces = vec![tasks(&["class-7a"]), tasks(&["class-7b"])];
        stage.at(A_PLUS, "GET /", whole);
        stage.at(B_PLUS, "GET /", page(shows).with_operations(pieces));
        let compared = stage.compares().unwrap();
        assert_eq!(compared.verdict, Said::LooksDifferent, "{shows}");
        let differs = compared.differs.unwrap();
        let pair = &differs.pairs[0];
        assert_eq!(pair.old.html == pair.new.html, looks_the_same);
        assert_eq!(says(&differs), (vec![true], true), "{shows}");
    }
}
