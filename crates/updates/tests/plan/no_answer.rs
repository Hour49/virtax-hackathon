//! A try whose question to the AI got no answer. It is used up, and it is no failure of the change.

use crate::stage::{Row, Stage, V};
use std::collections::BTreeMap;
use yours_core::ports::versions::LastFailure;
use yours_core::version::VersionResult;
use yours_testkit::build::version;
use yours_updates::plan::Refused;

const ONE: [Row<'_>; 1] = [("steps", "main", &["ana"])];

fn no_answer(number: u8) -> V {
    V::NoAnswer { number }
}

/// The owner reads a reason for each of the three. The next try hears only the one that is about the change.
#[test]
fn it_uses_up_its_try_and_the_next_one_hears_nothing_of_it() {
    let mut stage = Stage::new(&ONE);
    stage.begins("steps", 1);
    stage.of("steps", no_answer(1));
    assert_eq!(stage.result("steps"), Some(VersionResult::Failed));
    let row = &stage.record.versions[&version("steps")];
    assert_eq!(row.last_failure, None);

    stage.fails("steps", 2);
    let two = LastFailure::OtherTest {
        why: "two".to_owned(),
    };
    let why = two.clone();
    stage.of("steps", V::TryFails { number: 2, why });
    stage.begins("steps", 3);
    stage.of("steps", no_answer(3));
    let row = &stage.record.versions[&version("steps")];
    assert_eq!(row.last_failure, Some(two.clone()));
    let why = "There was no answer.".to_owned();
    let nothing = LastFailure::NotUsable { why };
    let all = BTreeMap::from([(1, nothing.clone()), (2, two), (3, nothing)]);
    assert_eq!(row.failures, all);

    let (parent, number) = (None, 4);
    let fourth = V::TryBegins { parent, number };
    stage.refuses_of("steps", fourth, &Refused::NoTryLeft);
}

#[test]
fn only_a_try_that_still_runs_can_end_like_this() {
    let next = Refused::NotTheNextTry;
    let mut stage = Stage::new(&ONE);
    stage.refuses_of("steps", no_answer(1), &next);
    stage.begins("steps", 1);
    stage.refuses_of("steps", no_answer(2), &next);
    // It has made a version.
    stage.fails("steps", 1);
    stage.refuses_of("steps", no_answer(1), &next);
    stage.begins("steps", 2);
    stage.refuses_of("steps", no_answer(1), &next);
}
