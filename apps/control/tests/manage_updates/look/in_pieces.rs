//! A version reads a list in smaller pieces. No page shows that, so the owner has to read it (spec 03, "Two pages side by
//! side").

use super::{asks, keeps, kept, looks, pages, pair};
use crate::browser::Shown;
use crate::stage::play;
use control::manage::updates::{IN_PIECES, NOT_SHOWN, OR_IN_PIECES, WHAT_ELSE};
use yours_core::ports::kept_pages::{Differs, KeptPages, KeptPagesError};
use yours_testkit::build::update;
use yours_testkit::kept_pages::KeptCall;

const LOOKS_DIFFERENT: &str = "This wish works with the new release, but it looks different there.";
const EITHER: &str = "This wish works with the new release, but it looks different there, or it reads a list in smaller pieces.";
const LEFT_OUT: &str = "journey check, step 9, on /tests";
const LEFT_OUT_IN_PIECES: &str = "journey check, step 9, on /tests: it reads a list in smaller pieces, and it may look different too";

/// A pair for each of them, and whether it says so.
fn pairs(of: &[(&str, bool)]) -> Differs {
    let names: Vec<_> = of.iter().map(|(name, _)| *name).collect();
    let mut differs = pages(&names);
    for (pair, (_, in_pieces)) in differs.pairs.iter_mut().zip(of) {
        pair.in_pieces = *in_pieces;
        differs.in_pieces |= *in_pieces;
    }
    differs
}

/// How often the sentence stands before the first pair, and then from the place of each pair to that of the next one.
fn says_it(page: &Shown, names: &[&str]) -> Vec<usize> {
    let text = page.text();
    let mut rest = text.as_str();
    let mut found = Vec::new();
    for name in names {
        let place = pair(name).place;
        let (before, after) = rest
            .split_once(&place)
            .unwrap_or_else(|| panic!("{place}: {text}"));
        found.push(before.matches(IN_PIECES).count());
        rest = after;
    }
    found.push(rest.matches(IN_PIECES).count());
    found
}

/// Once at the top, it would also speak about pages of which it is not true.
#[test]
fn it_stands_at_each_pair_that_it_is_about_and_nowhere_else() {
    play(async {
        let office = asks(&["steps"]).await;
        let names = ["one", "two", "three"];
        for [one, two, three] in [
            [false, true, false],
            [true, false, true],
            [true; 3],
            // Also what an older program kept.
            [false; 3],
        ] {
            let differs = pairs(&[("one", one), ("two", two), ("three", three)]);
            keeps(&office, &kept("steps", 1, differs)).await;
            let page = looks(&office, "steps").await;
            let expected = [0, one.into(), two.into(), three.into()];
            assert_eq!(says_it(&page, &names), expected, "{}", page.text());
        }
    });
}

/// Nobody finds out whether such a page looks different too. So the top is true either way, and nothing else on the page
/// says that one looks different.
#[test]
fn the_top_says_it_for_all_and_no_sentence_says_more_than_we_know() {
    // By these words, the owner of the live runs knows such a question (golden_2/live/owner.rs).
    assert!(EITHER.contains(OR_IN_PIECES) && !LOOKS_DIFFERENT.contains(OR_IN_PIECES));
    play(async {
        let office = asks(&["steps"]).await;
        let with = |differs: Differs, left_out: &str| Differs {
            left_out: vec![left_out.to_owned()],
            in_pieces: differs.in_pieces || left_out == LEFT_OUT_IN_PIECES,
            ..differs
        };
        let (none, one) = (pairs(&[("one", false)]), pairs(&[("one", true)]));
        for (what, differs, top) in [
            ("no list", none.clone(), LOOKS_DIFFERENT),
            (
                "no list, one left out",
                with(none.clone(), LEFT_OUT),
                LOOKS_DIFFERENT,
            ),
            ("a pair", one.clone(), EITHER),
            (
                "the last of two",
                pairs(&[("one", false), ("two", true)]),
                EITHER,
            ),
            ("a pair, one left out", with(one, LEFT_OUT), EITHER),
            ("only one left out", with(none, LEFT_OUT_IN_PIECES), EITHER),
            (
                "too large to be shown",
                with(pairs(&[]), LEFT_OUT_IN_PIECES),
                EITHER,
            ),
            // There is no page to show, but we know that no list is read in pieces.
            (
                "too large to be shown, and no list",
                with(pairs(&[]), LEFT_OUT),
                LOOKS_DIFFERENT,
            ),
        ] {
            keeps(&office, &kept("steps", 1, differs.clone())).await;
            let text = looks(&office, "steps").await.text();
            // Before anything that is about one pair.
            let place = pair("one").place;
            let (before, _) = text.split_once(&place).unwrap_or((text.as_str(), ""));
            assert_eq!(before.matches(top).count(), 1, "{what}: {text}");
            let rest = text.replacen(top, "", 1);
            assert!(!rest.contains("looks different"), "{what}: {text}");
            if top == LOOKS_DIFFERENT {
                assert!(!rest.contains("smaller pieces"), "{what}: {text}");
            }
            assert_eq!(text.contains(NOT_SHOWN), differs.pairs.is_empty(), "{what}");
            let has_heading = text.contains(WHAT_ELSE);
            assert_eq!(has_heading, !differs.left_out.is_empty(), "{what}: {text}");
            for line in &differs.left_out {
                assert!(text.contains(line), "{what}: {text}");
            }
        }
    });
}

/// Then nobody knows which of the two it was, and a yes counts all the same.
#[test]
fn without_the_pages_the_top_names_both() {
    play(async {
        let office = asks(&["steps"]).await;
        office.kept.remove(&update("first")).await.unwrap();
        let mut texts = vec![looks(&office, "steps").await.text()];
        // Those of another try are not the ones, whatever they say.
        keeps(&office, &kept("steps", 2, pages(&["one"]))).await;
        texts.push(looks(&office, "steps").await.text());
        keeps(&office, &kept("steps", 1, pages(&["one"]))).await;
        let why = "the reason".to_owned();
        for error in [
            KeptPagesError::Damaged { why: why.clone() },
            KeptPagesError::Failed { why },
        ] {
            office.kept.faults.next(KeptCall::Read, error);
            texts.push(looks(&office, "steps").await.text());
        }
        assert_eq!(office.kept.faults.left(), 0);
        for text in texts {
            assert!(text.contains(NOT_SHOWN), "{text}");
            assert_eq!(text.matches(EITHER).count(), 1, "{text}");
            assert!(!text.contains(IN_PIECES), "there is no pair: {text}");
        }
    });
}
