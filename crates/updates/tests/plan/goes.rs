//! One try can begin three times when it comes to no end, and then nobody asks again.

use crate::stage::{Row, Stage, V, build_work, built, new, old, old_work, records, test_work};
use yours_core::serves::AppVersion;
use yours_core::version::OldVersionSafety::{Safe, Unsafe};
use yours_core::version::{Part, TestedVersion, UpdateState, Verdict, VersionResult};
use yours_testkit::build::{version, wish};
use yours_updates::plan::{Event, GoesTo, MOST_GOES, Refused, Then, left_behind};

const ONE: [Row<'_>; 1] = [("steps", "main", &["ana"])];
const TWO: [Row<'_>; 2] = [("steps", "main", &["ana"]), ("extra", "steps", &["ben"])];

fn go(number: u8, go: u8) -> V {
    V::GoBegins { number, go }
}

fn back(number: u8, go: u8) -> V {
    V::GoGivenBack { number, go }
}

fn goes(stage: &Stage, id: &str) -> u8 {
    stage.record.versions[&version(id)].goes
}

/// Every go at this try, and none comes to an end.
fn all_goes(stage: &mut Stage, id: &str, number: u8) {
    for one in 1..=MOST_GOES {
        stage.of(id, go(number, one));
    }
}

#[test]
fn a_try_begins_three_times_and_not_a_fourth() {
    assert_eq!(MOST_GOES, 3);
    let mut stage = Stage::new(&ONE);
    stage.begins("steps", 1);
    for one in 1..=3 {
        assert_eq!(stage.work(), [build_work("steps", None, 1)], "go {one}");
        assert_eq!(stage.result("steps"), None);
        stage.of("steps", go(1, one));
        assert_eq!(goes(&stage, "steps"), one);
    }
    // It has cost no try, and no other one begins.
    assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
    assert_eq!(stage.work(), [old_work("steps")]);
    stage.refuses_of("steps", go(1, 4), &Refused::NoGoLeft);
    let next = V::TryBegins {
        parent: None,
        number: 2,
    };
    stage.refuses_of("steps", next, &Refused::NotTheNextTry);
}

/// The update goes on without it, and its people go where the test of the old version lets them.
#[test]
fn nobody_waits_for_a_version_without_a_go() {
    for (safety, to) in [(Safe, GoesTo::OldVersion), (Unsafe, GoesTo::MainApp)] {
        let mut stage = Stage::new(&ONE);
        stage.begins("steps", 1);
        all_goes(&mut stage, "steps", 1);
        let tested = Event::Tested {
            without_the_owner: false,
        };
        let waits = Refused::StillTesting(vec![version("steps")]);
        stage.refuses(&tested, &waits);
        stage.old_is("steps", safety);
        assert_eq!(stage.work(), []);
        assert_eq!(stage.goes_to("steps"), to);
        assert_eq!(stage.decision("steps").then, Then::TestAgain);
        stage.happens(tested);
        stage.goes_on_to(UpdateState::Done);
        let left = left_behind(&stage.record, &stage.versions);
        assert_eq!(left.contains(&version("steps")), safety == Unsafe);
        let uses = if safety == Safe {
            wish("steps")
        } else {
            AppVersion::Main
        };
        assert_eq!(stage.sends("ana", &wish("steps")), uses);
    }
}

#[test]
fn a_go_that_is_given_back_does_not_count() {
    let mut stage = Stage::new(&ONE);
    stage.begins("steps", 1);
    for _ in 0..3 * MOST_GOES {
        stage.of("steps", go(1, 1));
        stage.of("steps", back(1, 1));
        assert_eq!(goes(&stage, "steps"), 0);
    }
    stage.of("steps", go(1, 1));
    for _ in 0..3 * MOST_GOES {
        stage.of("steps", go(1, 2));
        stage.of("steps", back(1, 2));
        assert_eq!(goes(&stage, "steps"), 1);
    }
    // The last one that is left can be given back too, and then the try goes on.
    stage.of("steps", go(1, 2));
    stage.of("steps", go(1, 3));
    assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
    stage.of("steps", back(1, 3));
    assert_eq!(stage.result("steps"), None);
    assert_eq!(stage.work(), [build_work("steps", None, 1)]);
    stage.of("steps", go(1, 3));
    stage.of("steps", built("steps", 1));
    stage.all_pass_but("steps", None);
    assert_eq!(stage.result("steps"), Some(VersionResult::Passed));
}

#[test]
fn only_the_next_go_begins_and_only_the_last_one_is_given_back() {
    let next = Refused::NotTheNextGo;
    let mut stage = Stage::new(&ONE);
    stage.begins("steps", 1);
    for one in [0, 2, 3] {
        stage.refuses_of("steps", go(1, one), &next);
    }
    for one in [0, 2] {
        stage.refuses_of("steps", back(1, one), &next);
    }
    stage.of("steps", go(1, 1));
    stage.of("steps", go(1, 2));
    stage.refuses_of("steps", go(1, 1), &next);
    stage.refuses_of("steps", back(1, 1), &next);
    stage.refuses_of("steps", back(1, 4), &next);
    assert_eq!(goes(&stage, "steps"), 2);
}

/// A go belongs to the try that is running now.
#[test]
fn without_a_running_try_there_is_no_go() {
    let next = Refused::NotTheNextTry;
    let mut stage = Stage::new(&ONE);
    stage.refuses_of("steps", go(1, 1), &next);
    stage.begins("steps", 1);
    stage.refuses_of("steps", go(2, 1), &next);
    stage.of("steps", go(1, 1));
    stage.refuses_of("steps", back(2, 1), &next);
    stage.of("steps", built("steps", 1));
    // An answer that comes too late takes nothing from it.
    stage.refuses_of("steps", go(1, 2), &next);
    stage.refuses_of("steps", back(1, 1), &next);
    stage.refuses_of("gone", go(1, 1), &Refused::UnknownVersion);
}

/// The first try came to an end in its last go. The second one is other code.
#[test]
fn each_try_has_its_own_goes() {
    let mut stage = Stage::new(&ONE);
    stage.begins("steps", 1);
    all_goes(&mut stage, "steps", 1);
    stage.of("steps", built("steps", 1));
    let every: &[Part] = &[Part::OwnCheck, Part::OwnerChecks, Part::Comparison];
    assert_eq!(stage.work(), [test_work("steps", 1, every, &["ana"])]);
    stage.finds("steps", Part::OwnCheck, Verdict::Failed);

    stage.begins("steps", 2);
    assert_eq!(goes(&stage, "steps"), 0);
    let work = [build_work("steps", None, 2), old_work("steps")];
    assert_eq!(stage.work(), work);
    assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
    all_goes(&mut stage, "steps", 2);
    // Nobody knows what the second one would have been, so it is not "failed three times".
    assert_eq!(stage.result("steps"), Some(VersionResult::Unsure));
    assert_eq!(stage.work(), [old_work("steps")]);
}

/// The try of the child was for a build of its parent that is gone.
#[test]
fn on_another_build_of_the_parent_they_begin_again() {
    let mut stage = Stage::new(&TWO);
    stage.looks_different("steps", 1);
    stage.owner_says("steps", true);
    stage.begins("extra", 1);
    all_goes(&mut stage, "extra", 1);
    assert_eq!(stage.result("extra"), Some(VersionResult::Unsure));
    stage.owner_says("steps", false);
    stage.passes("steps", 2);
    assert_eq!(stage.result("extra"), None);
    stage.begins("extra", 1);
    assert_eq!(goes(&stage, "extra"), 0);
    let parent = Some(new("steps", 2));
    assert!(stage.work().contains(&build_work("extra", parent, 1)));
}

/// Nothing can be built on it, so its children don't wait either.
#[test]
fn the_children_of_a_version_without_a_go_stay_behind_too() {
    let mut stage = Stage::new(&TWO);
    stage.begins("steps", 1);
    all_goes(&mut stage, "steps", 1);
    assert_eq!(stage.result("extra"), Some(VersionResult::ParentFailed));
    assert_eq!(stage.work(), [old_work("steps"), old_work("extra")]);
    stage.old_is("steps", Unsafe);
    stage.old_is("extra", Safe);
    stage.happens(Event::Tested {
        without_the_owner: false,
    });
    assert_eq!(stage.goes_to("extra"), GoesTo::OldVersion);
}

/// A go says nothing about the rounds of tests, and a round nothing about the goes.
#[test]
fn goes_and_rounds_are_counted_apart() {
    let mut stage = Stage::new(&ONE);
    stage.begins("steps", 1);
    stage.of("steps", go(1, 1));
    stage.of("steps", go(1, 2));
    stage.of("steps", built("steps", 1));
    let build = new("steps", 1);
    let round = |round| V::TestsBegin {
        build: build.clone(),
        round,
    };
    stage.of("steps", round(1));
    stage.of("steps", round(2));
    let given_back = V::RoundGivenBack {
        build: build.clone(),
        round: 2,
    };
    stage.of("steps", given_back);
    let row = &stage.record.versions[&version("steps")];
    assert_eq!((row.goes, row.rounds[&build]), (2, 1));
    assert_eq!(row.rounds.get(&old("steps")), None);
    stage.of("steps", records(&build, "ana", Verdict::Passed));
}

/// A ledger from before has no number there.
#[test]
fn a_row_without_goes_can_be_read() {
    let row =
        r#"{ "tries": { "parent": null, "number": 1, "last": "running" }, "old_version": null }"#;
    let row: TestedVersion = serde_json::from_str(row).unwrap();
    assert_eq!(row.goes, 0);
}
