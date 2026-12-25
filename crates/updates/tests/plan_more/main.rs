//! Tests of the builder, next to those in `tests/plan`, on the same stage.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod since;
#[allow(dead_code)]
#[path = "../plan/stage.rs"]
mod stage;

use stage::{Row, Stage, V, new, old, old_work, test_work};
use yours_core::ports::versions::LastFailure;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, Verdict, VersionResult};
use yours_testkit::build::version;
use yours_updates::plan::{
    Event, GoesTo, MOST_ROUNDS, PageFinding, Refused, Then, left_behind, verdict_of,
};

const FAMILY: [Row<'_>; 2] = [("child", "top", &["ana"]), ("top", "main", &["ben"])];

/// Nobody knows about the parent, so its child waits. That holds up neither the update nor the
/// people: they go where the tests of the old versions let them.
#[test]
fn a_child_of_an_unsure_parent_does_not_hold_up_the_update() {
    let mut stage = Stage::new(&FAMILY);
    stage.is_built("top", 1);
    stage.all_pass_but("top", Some(Part::OwnerChecks));
    stage.finds("top", Part::OwnerChecks, Verdict::Unsure);
    assert_eq!(stage.result("child"), Some(VersionResult::ParentFailed));
    let again = test_work("top", 1, &[Part::OwnerChecks], &[]);
    assert_eq!(stage.work(), [again, old_work("top"), old_work("child")]);
    stage.old_is("top", Unsafe);
    stage.old_is("child", Safe);
    stage.happens(Event::Tested {
        without_the_owner: false,
    });
    assert_eq!(stage.goes_to("child"), GoesTo::OldVersion);
    assert_eq!(stage.decision("child").then, Then::WaitForParent);
    assert_eq!(stage.goes_to("top"), GoesTo::MainApp);
}

/// The page of the question says that it is not built again. A test that fails later, for example the one of somebody
/// who joined after the answer, changes nothing about that.
#[test]
fn a_no_to_a_check_that_proves_nothing_stays_the_end_when_another_test_fails_later() {
    let mut stage = Stage::new(&[("steps", "main", &["ana"])]);
    stage.is_built("steps", 1);
    stage.finds("steps", Part::OwnCheck, Verdict::LooksDifferent);
    stage.all_pass_but("steps", Some(Part::OwnCheck));
    stage.owner_says("steps", false);
    stage.finds("steps", Part::OwnerChecks, Verdict::Failed);
    assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
    assert_eq!(stage.work(), [old_work("steps")]);
}

/// A test of the child ends while the owner says no to its parent, and then yes after all. The answer
/// is about the same two builds, so it is not lost.
#[test]
fn an_answer_about_a_child_counts_while_the_owner_thinks_again() {
    let mut stage = Stage::new(&FAMILY);
    stage.looks_different("top", 1);
    stage.owner_says("top", true);
    stage.is_built("child", 1);
    stage.owner_says("top", false);
    stage.all_pass_but("child", None);
    assert_eq!(stage.goes_to("child"), GoesTo::MainApp);
    stage.owner_says("top", true);
    assert_eq!(stage.goes_to("child"), GoesTo::NewVersion);
}

/// One page is redesigned and another one was cut off. The owner is not asked, so no yes can let the
/// unfinished comparison pass.
#[test]
fn a_redesigned_page_does_not_hide_one_that_was_not_compared() {
    let mut stage = Stage::new(&[("steps", "main", &["ana"])]);
    stage.is_built("steps", 1);
    stage.all_pass_but("steps", Some(Part::Comparison));
    let pages = [PageFinding::Redesigned, PageFinding::NotCompared];
    stage.finds("steps", Part::Comparison, verdict_of(pages));
    assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
    assert_eq!(stage.decision("steps").then, Then::TestAgain);
}

const ALONE: [Row<'_>; 1] = [("steps", "main", &["ana"])];

fn begins(build: &yours_core::ids::BuildHash, round: u8) -> V {
    let build = build.clone();
    V::TestsBegin { build, round }
}

/// The rounds of the new build end first, then those of the old one. After that nothing is left to do,
/// and nobody goes to either of them.
#[test]
fn tests_that_say_nothing_end_after_the_last_round() {
    for says_unsure in [true, false] {
        let mut stage = Stage::new(&ALONE);
        stage.is_built("steps", 1);
        stage.all_pass_but("steps", Some(Part::OwnCheck));
        let again = test_work("steps", 1, &[Part::OwnCheck], &[]);
        for round in 1..=MOST_ROUNDS {
            assert_eq!(stage.work()[0], again, "before round {round}");
            stage.of("steps", begins(&new("steps", 1), round));
            if says_unsure {
                stage.finds("steps", Part::OwnCheck, Verdict::Unsure);
            }
        }
        assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
        let tested = Event::Tested {
            without_the_owner: false,
        };
        for round in 1..=MOST_ROUNDS {
            assert_eq!(stage.work(), [old_work("steps")], "before round {round}");
            let testing = Refused::StillTesting(vec![version("steps")]);
            stage.refuses(&tested, &testing);
            stage.of("steps", begins(&old("steps"), round));
        }
        assert_eq!(stage.work(), []);
        stage.happens(tested);
        assert_eq!(stage.goes_to("steps"), GoesTo::MainApp);
    }
}

/// What the last round found still counts, also when another part of it said nothing before.
#[test]
fn an_answer_in_the_last_round_counts() {
    let mut stage = Stage::new(&ALONE);
    stage.is_built("steps", 1);
    for round in 1..=MOST_ROUNDS {
        stage.of("steps", begins(&new("steps", 1), round));
    }
    stage.all_pass_but("steps", None);
    assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
    assert_eq!(stage.goes_to("steps"), GoesTo::NewVersion);
}

#[test]
fn rounds_are_counted_one_by_one_and_for_each_build() {
    let mut stage = Stage::new(&ALONE);
    let refuses = |stage: &Stage, build, round, why| {
        stage.refuses_of("steps", begins(build, round), &why);
    };
    let (first, second) = (new("steps", 1), new("steps", 2));
    refuses(&stage, &first, 1, Refused::OtherBuild);
    stage.is_built("steps", 1);
    refuses(&stage, &first, 0, Refused::NotTheNextRound);
    refuses(&stage, &first, 2, Refused::NotTheNextRound);
    for round in 1..=MOST_ROUNDS {
        stage.of("steps", begins(&first, round));
    }
    refuses(&stage, &first, 1, Refused::NotTheNextRound);
    refuses(&stage, &first, MOST_ROUNDS + 1, Refused::NoRoundLeft);
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    stage.is_built("steps", 2);
    // Code that is new gets its own rounds, and the old one is not tested any more.
    refuses(&stage, &first, 1, Refused::OtherBuild);
    stage.of("steps", begins(&second, 1));
}

fn given_back(build: &yours_core::ids::BuildHash, round: u8) -> V {
    let build = build.clone();
    V::RoundGivenBack { build, round }
}

/// Our own failure ended the round. It may happen as often as it likes, also in the last round, and for
/// the old version as well.
#[test]
fn a_round_that_is_given_back_does_not_count() {
    let mut stage = Stage::new(&ALONE);
    stage.is_built("steps", 1);
    let is_old = [false, true];
    for (build, is_old) in [new("steps", 1), old("steps")].iter().zip(is_old) {
        for round in 1..=MOST_ROUNDS {
            for _ in 0..5 {
                stage.of("steps", begins(build, round));
                if !is_old && round == MOST_ROUNDS {
                    // The answers of the round stay.
                    stage.finds("steps", Part::OwnCheck, Verdict::Passed);
                }
                stage.of("steps", given_back(build, round));
                // Nobody knows if the first one was stored.
                stage.of("steps", given_back(build, round));
                let left = &stage.record.versions[&version("steps")].rounds[build];
                assert_eq!(*left, round - 1);
                assert!(!stage.work().is_empty());
            }
            stage.of("steps", begins(build, round));
        }
        let its = stage.record.versions[&version("steps")].tries.clone();
        let yours_core::version::Try::Built(new) = its.unwrap().last else {
            panic!("it was built");
        };
        assert_eq!(new.found, [(Part::OwnCheck, Verdict::Passed)].into());
    }
    assert_eq!(stage.work(), []);
}

#[test]
fn only_the_last_round_can_be_given_back() {
    let mut stage = Stage::new(&ALONE);
    stage.is_built("steps", 1);
    let (first, second) = (new("steps", 1), new("steps", 2));
    let refuses = |stage: &Stage, build, round, why| {
        stage.refuses_of("steps", given_back(build, round), &why);
    };
    refuses(&stage, &first, 0, Refused::NotTheNextRound);
    refuses(&stage, &first, 2, Refused::NotTheNextRound);
    for round in 1..=MOST_ROUNDS {
        stage.of("steps", begins(&first, round));
    }
    refuses(&stage, &first, 1, Refused::NotTheNextRound);
    refuses(&stage, &second, 1, Refused::OtherBuild);
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    stage.is_built("steps", 2);
    refuses(&stage, &first, MOST_ROUNDS, Refused::OtherBuild);
}

fn silent(build: &yours_core::ids::BuildHash, part: Part, place: &str) -> V {
    let (build, why) = (build.clone(), format!("no answer at {place}"));
    let why = LastFailure::OtherTest { why };
    V::Silent { build, part, why }
}

/// The first time it can be anything. If a new world ends in the same place, it is the version, and the
/// next try hears where.
#[test]
fn the_same_silence_in_two_rounds_is_a_failure() {
    let mut stage = Stage::new(&ALONE);
    stage.is_built("steps", 1);
    stage.all_pass_but("steps", Some(Part::Comparison));
    let first = new("steps", 1);
    stage.of("steps", begins(&first, 1));
    for _ in 0..3 {
        // The same one again, because nobody knew if it was stored.
        stage.of("steps", silent(&first, Part::Comparison, "/steps"));
        assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
    }
    stage.of("steps", begins(&first, 2));
    for _ in 0..2 {
        stage.of("steps", silent(&first, Part::Comparison, "/steps"));
        assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
    }
    let why = "no answer at /steps".to_owned();
    let last = &stage.record.versions[&version("steps")].last_failure;
    assert_eq!(*last, Some(LastFailure::OtherTest { why }));
}

/// Another place, another part or another build is another silence. It stays unsure to the end.
#[test]
fn another_silence_is_no_proof() {
    let mut stage = Stage::new(&ALONE);
    stage.is_built("steps", 1);
    let first = new("steps", 1);
    for (round, part, place) in [
        (1, Part::OwnCheck, "/a"),
        (2, Part::OwnerChecks, "/a"),
        (3, Part::OwnCheck, "/b"),
    ] {
        stage.of("steps", begins(&first, round));
        stage.of("steps", silent(&first, part, place));
        assert_eq!(
            stage.result("steps"),
            (round == 3).then_some(VersionResult::Unsure)
        );
    }
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);
    stage.is_built("steps", 2);
    let second = new("steps", 2);
    for round in 1..=3 {
        stage.of("steps", begins(&second, round));
    }
    stage.of("steps", silent(&second, Part::OwnerChecks, "/a"));
    let tries = stage.record.versions[&version("steps")].tries.clone();
    let yours_core::version::Try::Built(new) = tries.unwrap().last else {
        panic!("it was built");
    };
    assert_eq!(new.found[&Part::OwnerChecks], Verdict::Unsure);
}

/// The text of the page before it can change. The step counts.
#[test]
fn the_same_step_of_a_check_is_the_same_place() {
    let failure = |step: u64, text: &str| {
        let failure = serde_json::json!({
            "version": 1, "scene": 1, "step": step, "operation": "open", "reason": "request_failed",
            "observed": { "path": "/", "status": null, "text": text, "truncated": false },
        });
        LastFailure::CheckFailed(serde_json::from_value(failure).unwrap())
    };
    for (step, fails) in [(1, true), (2, false)] {
        let mut stage = Stage::new(&ALONE);
        stage.is_built("steps", 1);
        stage.all_pass_but("steps", Some(Part::OwnCheck));
        let build = new("steps", 1);
        for (round, why) in [(1, failure(1, "one")), (2, failure(step, "two"))] {
            stage.of("steps", begins(&build, round));
            let (build, part) = (build.clone(), Part::OwnCheck);
            stage.of("steps", V::Silent { build, part, why });
        }
        let result = stage.result("steps");
        assert_eq!(result == Some(VersionResult::Failed), fails, "step {step}");
    }
}

/// The next try gets it. Tries on another build of the parent begin without one.
#[test]
fn the_last_failure_stays_until_the_tries_begin_again() {
    let mut stage = Stage::new(&FAMILY);
    stage.looks_different("top", 1);
    stage.owner_says("top", true);
    stage.begins("child", 1);
    let why = LastFailure::NotUsable { why: "no".into() };
    let fails = |number| V::TryFails {
        number,
        why: why.clone(),
    };
    stage.refuses_of("child", fails(2), &Refused::NotTheNextTry);
    stage.of("child", fails(1));
    stage.of("child", V::NotUsable { number: 1 });
    stage.begins("child", 2);
    let kept = |stage: &Stage| {
        stage.record.versions[&version("child")]
            .last_failure
            .clone()
    };
    assert_eq!(kept(&stage), Some(why.clone()));
    stage.owner_says("top", false);
    stage.passes("top", 2);
    stage.begins("child", 1);
    assert_eq!(kept(&stage), None);
}

/// Whoever could not go anywhere is on the main app, whether tries were left or not. Their old version
/// must not run on the new data.
#[test]
fn only_a_safe_old_version_is_not_left_behind() {
    let rows: [Row<'_>; 4] = [
        ("passes", "main", &["ana"]),
        ("safe", "main", &["ben"]),
        ("unsafe", "main", &["eva"]),
        ("unsure", "main", &["dan"]),
    ];
    let mut stage = Stage::new(&rows);
    stage.passes("passes", 1);
    for (id, safety) in [("safe", Safe), ("unsafe", Unsafe)] {
        stage.fails(id, 1);
        stage.old_is(id, safety);
    }
    stage.is_built("unsure", 1);
    for round in 1..=MOST_ROUNDS {
        stage.of("unsure", begins(&new("unsure", 1), round));
        stage.of("unsure", begins(&old("unsure"), round));
    }
    assert_eq!(left_behind(&stage.record, &stage.versions), [].into());
    stage.happens(Event::Tested {
        without_the_owner: false,
    });
    stage.happens(Event::Prepared);
    let switch = yours_testkit::build::operation("the-switch");
    stage.refuses(
        &Event::ClearedUp,
        &Refused::WrongState(yours_core::version::UpdateState::Ready),
    );
    stage.happens(Event::SwitchBegins(switch.clone()));
    stage.happens(Event::Switched(switch));
    let left = left_behind(&stage.record, &stage.versions);
    assert_eq!(left, [version("unsafe"), version("unsure")].into());
    assert!(!stage.record.cleared_up);
    stage.happens(Event::ClearedUp);
    assert!(stage.record.cleared_up);
}
