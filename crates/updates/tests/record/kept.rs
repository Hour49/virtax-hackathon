//! What the owner gets to look at, and what they hear about the rest.

mod in_pieces;

use crate::site::*;
use serde_json::json;
use std::collections::BTreeSet;
use yours_core::formats::journey::JourneyId;
use yours_core::ports::kept_pages::{Differs, KeptPage};
use yours_core::ports::updates::Compared;
use yours_core::version::{NotSeen, Verdict as Said};
use yours_updates::compare::{
    CompareInput, Comparison, Fault, Gap, Look, NoPage, Reason, StepKey, Verdict,
};
use yours_updates::record::{MOST_KEPT_BYTES, MOST_KEPT_PAIRS, compared};

const PAGES: [&str; 6] = ["/", "/messages?of=me", "/kestrel", "/4", "/5", "/6"];

/// One step for each page. Each world shows its own name, and every page has a style file.
fn stage_with_pages() -> Stage {
    let steps: Vec<_> = PAGES.iter().map(|page| json!({ "open": page })).collect();
    let mut stage = stage(json!(steps));
    stage.app.known_pages = ["/", "/messages", "/tests"].map(str::to_owned).into();
    for (world, name) in NAMES.iter().enumerate() {
        stage.at(
            world,
            "GET /style.css?v=1",
            css(format!("p{{content:'{name}'}}")),
        );
        for page in PAGES {
            let link = "<link rel=\"stylesheet\" href=\"/style.css?v=1\">";
            let text = format!("{link}<p>{name} at {page}</p>");
            stage.at(world, &format!("GET {page}"), html(&text));
        }
    }
    stage
}

fn at(number: u16) -> StepKey {
    key("check", number, "pupil-1")
}

fn person(step: StepKey) -> Verdict {
    Verdict::NeedsPerson(Reason {
        kind: Look::LooksDifferent,
        step: Some(step),
        place: Some("node 7".to_owned()),
    })
}

/// A person has to look at these steps. All others are the same.
fn asks_about(steps: impl IntoIterator<Item = u16>) -> Comparison {
    let same = (1..=6).map(|step| (at(step), Verdict::Same));
    let mut all: std::collections::BTreeMap<_, _> = same.collect();
    all.extend(steps.into_iter().map(|step| (at(step), person(at(step)))));
    Comparison {
        overall: all.values().max().cloned().unwrap(),
        steps: all,
        unreached: BTreeSet::new(),
    }
}

fn differs(input: &CompareInput, comparison: &Comparison) -> Differs {
    let compared = compared(input, comparison).unwrap();
    assert_eq!(compared.verdict, Said::LooksDifferent);
    compared.differs.unwrap()
}

fn page_of(world: usize, page: &str) -> impl Fn(&KeptPage) -> bool {
    move |kept| {
        let (name, styles) = (NAMES[world], &kept.styles);
        let style = styles.iter().next();
        kept.address.as_str() == page
            && kept.html.contains(&format!("<p>{name} at {page}</p>"))
            && styles.len() == 1
            && style.is_some_and(|(address, text)| {
                address.as_str() == "/style.css?v=1" && *text == format!("p{{content:'{name}'}}")
            })
    }
}

/// What people use now, and what they would get. The plain apps have no wish, so they would show nothing of
/// what the owner is asked about.
#[test]
fn the_owner_gets_the_wish_on_the_old_app_and_on_the_new_one() {
    let input = stage_with_pages().records();
    let differs = differs(&input, &asks_about([2, 3]));
    assert_eq!((differs.pairs.len(), differs.left_out.len()), (2, 0));
    for (pair, page) in differs.pairs.iter().zip(&PAGES[1..]) {
        assert!(page_of(A_PLUS, page)(&pair.old), "{page}");
        assert!(page_of(B_PLUS, page)(&pair.new), "{page}");
    }
    let places: Vec<_> = differs
        .pairs
        .iter()
        .map(|pair| pair.place.as_str())
        .collect();
    assert!(places[0].contains("step 2") && places[0].contains("/messages"));
    // Our page shows it, so it has no word of a version, and nothing of a person.
    assert!(!places[0].contains("of=me"), "{places:?}");
    assert!(places[1].contains("step 3") && !places[1].contains("kestrel"));
}

/// Nobody is asked then, and pages of people are not kept for nothing.
#[test]
fn without_a_question_there_are_no_pages() {
    let input = stage_with_pages().records();
    let failed = Verdict::Failed(Reason {
        kind: Fault::Content,
        step: Some(at(1)),
        place: None,
    });
    let unsure = Verdict::Unsure(Reason {
        kind: Gap::CutOffRun,
        step: None,
        place: None,
    });
    for overall in [Verdict::Same, unsure, failed] {
        let comparison = Comparison {
            overall,
            ..asks_about([2])
        };
        assert_eq!(compared(&input, &comparison).unwrap().differs, None);
    }
}

/// A page that differs shows up in every step that opens it.
#[test]
fn the_same_two_pages_are_there_once() {
    let steps = json!([{"open": "/"}, {"open": "/"}, {"open": "/"}]);
    let stage = stage(steps);
    for (world, name) in NAMES.iter().enumerate() {
        stage.at(world, "GET /", html(name));
    }
    let mut input = stage.records();
    // The third time, the new one shows something else.
    let third = input.b_plus.steps.get_mut(&at(3)).unwrap();
    third.page.as_mut().unwrap().body = b"something else".to_vec();
    let mut comparison = asks_about([1, 2, 3]);
    comparison.steps.retain(|step, _| step.step <= 3);
    let differs = differs(&input, &comparison);
    assert_eq!((differs.pairs.len(), differs.left_out.len()), (2, 0));
    assert!(differs.pairs[0].place.contains("step 1"));
    assert!(differs.pairs[1].place.contains("step 3"));
}

#[test]
fn more_pairs_than_the_owner_can_look_at_are_only_named() {
    assert_eq!(MOST_KEPT_PAIRS, 4);
    let input = stage_with_pages().records();
    let differs = differs(&input, &asks_about(1..=6));
    assert_eq!(differs.pairs.len(), 4);
    let expected = ["step 5", "step 6"];
    assert_eq!(differs.left_out.len(), expected.len());
    for (place, step) in differs.left_out.iter().zip(expected) {
        assert!(place.contains(step) && place.contains("check"), "{place}");
    }
}

/// A version can make its page as large as it likes. The owner still sees the others, and hears of this one.
#[test]
fn what_is_too_large_is_named_and_the_next_one_still_fits() {
    let input = |bytes: usize| {
        let mut input = stage_with_pages().records();
        let page = input.b_plus.steps.get_mut(&at(1)).unwrap();
        page.page.as_mut().unwrap().body = vec![b'a'; bytes];
        input
    };
    let size = |input: &CompareInput| {
        let differs = differs(input, &asks_about([1, 2]));
        let pairs = differs.pairs.iter();
        let bytes = pairs.map(|pair| pair.old.bytes() + pair.new.bytes()).sum();
        (differs.pairs.len(), differs.left_out, bytes)
    };
    let (_, _, small): (_, _, usize) = size(&input(0));
    let (pairs, left_out, bytes) = size(&input(MOST_KEPT_BYTES - small));
    assert_eq!((pairs, left_out.len(), bytes), (2, 0, MOST_KEPT_BYTES));
    // One more, and the second one does not fit any more.
    let (pairs, left_out, _) = size(&input(MOST_KEPT_BYTES - small + 1));
    assert_eq!((pairs, left_out.len()), (1, 1));
    assert!(left_out[0].contains("step 2"), "{left_out:?}");
    // The first one alone is too much.
    let (pairs, left_out, _) = size(&input(MOST_KEPT_BYTES));
    assert_eq!((pairs, left_out.len()), (1, 1));
    assert!(left_out[0].contains("step 1"), "{left_out:?}");

    // Its style files count too.
    let mut heavy = input(0);
    let page = heavy.b_plus.steps.get_mut(&at(1)).unwrap();
    let style = page.styles.values_mut().next().unwrap();
    *style = vec![b'a'; MOST_KEPT_BYTES];
    let (pairs, left_out, _) = size(&heavy);
    assert_eq!((pairs, left_out.len()), (1, 1));
}

/// The comparison calls these a fault, so they should never come here. If they do, nobody is told that all
/// is there.
#[test]
fn a_side_that_cannot_be_shown_is_named_too() {
    let mut input = stage_with_pages().records();
    input.b_plus.steps.get_mut(&at(1)).unwrap().page = Err(NoPage::NotShown);
    let page = input.a_plus.steps.get_mut(&at(2)).unwrap();
    page.page.as_mut().unwrap().body = vec![0xff];
    input.b_plus.steps.remove(&at(3));
    let differs = differs(&input, &asks_about([1, 2, 3, 4]));
    assert_eq!(differs.pairs.len(), 1);
    assert_eq!(differs.left_out.len(), 3, "{:?}", differs.left_out);
}

/// "The same" is said only about what the journeys reached.
#[test]
fn it_says_which_pages_no_journey_opened() {
    let input = stage_with_pages().records();
    let unreached: BTreeSet<_> = ["/tests".to_owned()].into();
    let not_seen = |comparison: Comparison| {
        let comparison = Comparison {
            unreached: unreached.clone(),
            ..comparison
        };
        compared(&input, &comparison).unwrap().not_seen.pages
    };
    assert_eq!(not_seen(asks_about([])), unreached);
    assert_eq!(not_seen(asks_about([1])), unreached);
    // It ended early, so the list would say more about the end than about the journeys.
    let cut_off = Verdict::Unsure(Reason {
        kind: Gap::SilentVersion,
        step: Some(at(2)),
        place: None,
    });
    let ended = Comparison {
        overall: cut_off,
        ..asks_about([])
    };
    assert_eq!(not_seen(ended), BTreeSet::new());
}

/// Only the people of the check and the author use the version in its worlds, so the others can't play.
#[test]
fn it_says_which_journeys_were_not_played() {
    let open = || json!([{ "open": "/" }]);
    let mut stage = stage_with_pages();
    stage.app.journeys = vec![
        journey("mine", &[("pupil-1", open())]),
        journey("both", &[("pupil-1", open()), ("teacher-1", open())]),
        journey("teacher", &[("teacher-1", open())]),
    ];
    let of = |compared: Compared| (compared.verdict, compared.not_seen);
    let journeys = ["both", "teacher"].map(|id| JourneyId::new(id).unwrap());
    let expected = NotSeen {
        pages: BTreeSet::new(),
        journeys: journeys.into(),
        check_step: None,
    };
    assert_eq!(of(stage.compares().unwrap()), (Said::Passed, expected));

    stage.author = Some(yours_testkit::build::person("teacher-1"));
    let all = (Said::Passed, NotSeen::default());
    assert_eq!(of(stage.compares().unwrap()), all, "the author played");
    stage.author = None;

    stage.compare = |input| Comparison {
        overall: Verdict::Failed(Reason {
            kind: Fault::Content,
            step: input.steps.first().cloned(),
            place: None,
        }),
        ..all_same(input)
    };
    let failed = (Said::Failed, NotSeen::default());
    assert_eq!(of(stage.compares().unwrap()), failed);

    stage.app.journeys.truncate(1);
    stage.compare = all_same;
    assert_eq!(of(stage.compares().unwrap()), all);
}
