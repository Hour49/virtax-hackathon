//! Somebody has saved something since the copy: what the row forgets then, and what it keeps.

use crate::stage::{Stage, V, records, test_work};
use yours_core::ids::Hash;
use yours_core::version::{Part, UpdateState, Verdict, VersionResult};
use yours_testkit::build::{person, version};
use yours_updates::plan::{Event, MOST_COPIES, MOST_ROUNDS, Refused};

fn saved_since(copy: u8, name: &str) -> Event {
    let people = [(version("steps"), [person(name)].into())].into();
    Event::SavedSince { copy, people }
}

/// Their records are looked for again.
fn is_found(stage: &mut Stage, name: &str) {
    let found = records(&stage.build("steps"), name, Verdict::Passed);
    stage.of("steps", found);
}

/// `ana` and `ben` use it, a person had to decide, and it needed all its rounds.
fn passed() -> Stage {
    let mut stage = Stage::new(&[("steps", "main", &["ana", "ben"])]);
    stage.is_built("steps", 1);
    let build = stage.build("steps");
    for round in 1..=MOST_ROUNDS {
        let build = build.clone();
        stage.of("steps", V::TestsBegin { build, round });
    }
    stage.all_pass_but("steps", Some(Part::Comparison));
    stage.finds("steps", Part::Comparison, Verdict::LooksDifferent);
    for name in ["ana", "ben"] {
        let had = V::HadInTheCopy {
            build: build.clone(),
            person: person(name),
            records: Hash::of(name.as_bytes()),
        };
        stage.of("steps", had);
    }
    stage.owner_says("steps", true);
    assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
    stage
}

#[test]
fn only_their_answer_is_taken_back_and_the_rounds_begin_again() {
    let mut stage = passed();
    stage.happens(saved_since(2, "ana"));
    assert_eq!(stage.record.later_copies, 1);
    assert_eq!(stage.record.state, UpdateState::Migrated);
    assert_eq!(stage.result("steps"), None);
    assert_eq!(stage.work(), [test_work("steps", 1, &[], &["ana"])]);
    let again = V::TestsBegin {
        build: stage.build("steps"),
        round: 1,
    };
    stage.of("steps", again);
    is_found(&mut stage, "ana");
    // Nobody is asked a second time.
    assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
}

/// After a crash nobody knows if the first one was stored. By then they can have been tested again.
#[test]
fn the_same_again_takes_nothing_back() {
    let mut stage = passed();
    stage.happens(saved_since(2, "ana"));
    is_found(&mut stage, "ana");
    let before = stage.record.clone();
    stage.happens(saved_since(2, "ana"));
    assert_eq!(stage.record, before);
}

#[test]
fn copies_come_one_after_the_other_and_have_a_limit() {
    let mut stage = passed();
    for wrong in [0, 1, 3] {
        stage.refuses(&saved_since(wrong, "ana"), &Refused::NotTheNextCopy);
    }
    for copy in 2..=MOST_COPIES {
        stage.happens(saved_since(copy, "ana"));
    }
    let one_more = saved_since(MOST_COPIES + 1, "ana");
    stage.refuses(&one_more, &Refused::NotTheNextCopy);
}

/// From then on everybody's place is fixed, and nothing is tested any more.
#[test]
fn it_counts_only_while_versions_are_tested() {
    let mut stage = passed();
    stage.happens(Event::Tested {
        without_the_owner: false,
    });
    for event in [saved_since(2, "ana"), Event::WithoutTheOwner] {
        let state = UpdateState::VersionsTested;
        stage.refuses(&event, &Refused::WrongState(state));
    }
}

#[test]
fn whoever_does_not_want_to_answer_is_not_asked_again() {
    let mut stage = Stage::new(&[("steps", "main", &["ana"])]);
    stage.looks_different("steps", 1);
    let asks = |stage: &Stage| format!("{:?}", stage.work()).contains("AskOwner");
    assert!(asks(&stage));
    stage.happens(Event::WithoutTheOwner);
    assert!(!asks(&stage));
    assert_eq!(stage.result("steps"), Some(VersionResult::NeedsPerson));
}
