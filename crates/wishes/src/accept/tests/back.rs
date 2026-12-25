//! Taking a yes back, and returning to it (AC 12).

use super::outside::Trouble;
use super::stage::{Idea, Stage, ana, both, steps, tried};
use crate::accept::{Problem, Stands};
use yours_core::ids::BuildHash;
use yours_core::serves::AppVersion;
use yours_core::version::{BuiltOn, WishState};
use yours_testkit::build::{person, version, wish};
use yours_testkit::orders::in_every_order;
use yours_testkit::run;
use yours_testkit::school::School;

#[test]
fn there_and_back() {
    let stage = tried();
    stage.ticks(&stage.page(), "one").unwrap();
    let trials = stage.program();
    assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Accepted));
    for time in ["the first time", "the second time"] {
        assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
        assert_eq!(*stage.row(&ana()).version(), AppVersion::Main, "{time}");
        stage.is_kept(WishState::Accepted, time);
        assert_eq!(run(trials.go_to(&ana(), &wish("steps"))), Ok(()));
        assert_eq!(*stage.row(&ana()).version(), wish("steps"), "{time}");
        assert_eq!(stage.opens(&stage.their_fork(), "/"), "my home\n");
        assert!(stage.has_tick("one"));
    }
    stage.ticks(&stage.page(), "two").unwrap();
    assert!(stage.has_tick("two"));
}

/// A second wish of the same person is built on the version that they use.
#[test]
fn a_second_wish_is_built_on_the_first() {
    let plans = Idea {
        parent: wish("steps"),
        ..Idea::plans()
    };
    let stage = Stage::with(School::invented(), &[Idea::steps(), plans.clone()]);
    stage.build(&Idea::steps());
    let trials = stage.program();
    run(trials.start(&ana(), &steps())).unwrap();
    assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Accepted));
    let checked = stage.build(&plans);
    let second = version("plans");
    run(trials.start(&ana(), &second)).unwrap();
    assert_eq!(
        stage.opens(&stage.their_fork(), "/plans"),
        "My plans\nOne\n"
    );
    assert_eq!(
        stage.opens(&stage.their_fork(), "/steps"),
        "My steps\nOne\n"
    );
    let [first, build] = ["steps", "plans"].map(|id| stage.record(id).build.unwrap());
    let on = BuiltOn::Version(first.hash);
    let hash = BuildHash::of(&on, &checked.files, &checked.check.into());
    assert_eq!(build.hash, hash.unwrap());

    // The first one stays, and they can go back to it.
    assert_eq!(run(trials.yes(&ana(), &second)), Ok(Stands::Accepted));
    assert_eq!(run(trials.tidy()), Ok(()));
    let first = stage.record("steps");
    assert_eq!(first.state, WishState::Accepted);
    assert_eq!(run(trials.go_to(&ana(), &wish("steps"))), Ok(()));
    assert_eq!(
        stage.opens(&stage.their_fork(), "/steps"),
        "My steps\nOne\n"
    );
    assert_eq!(run(trials.go_to(&ana(), &wish("plans"))), Ok(()));
    assert_eq!(
        stage.opens(&stage.their_fork(), "/plans"),
        "My plans\nOne\n"
    );
}

#[test]
fn going_back_ends_a_trial() {
    let stage = tried();
    let trials = stage.program();
    assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
    assert_eq!(run(trials.tidy()), Ok(()));
    stage.is_ended(WishState::Refused, "after going back");
}

#[test]
fn only_to_their_own_accepted_versions_of_the_live_release() {
    let stage = Stage::with_plans();
    let trials = stage.program();
    let is_refused = |who: &str, to: &str, problem: Problem| {
        let row = stage.row(&person(who));
        let answer = run(trials.go_to(&person(who), &wish(to)));
        assert_eq!(answer, Err(problem), "{who} to {to}");
        assert_eq!(stage.row(&person(who)), row, "{who} to {to}");
    };
    is_refused("pupil-1", "steps", Problem::NoSuchWish);
    run(trials.start(&ana(), &steps())).unwrap();
    // It is not theirs yet, and the trial goes on.
    is_refused("pupil-1", "steps", Problem::NoSuchWish);
    assert_eq!(run(trials.yes(&ana(), &steps())), Ok(Stands::Accepted));
    is_refused("pupil-2", "steps", Problem::NoSuchWish);
    is_refused("pupil-1", "plans", Problem::NoSuchWish);
    is_refused("pupil-1", "nobodys", Problem::NoSuchWish);

    // Only an update can carry it over to another release.
    stage.update();
    is_refused("pupil-1", "steps", Problem::Changed);
    assert_eq!(run(trials.tidy()), Ok(()));
    stage.is_kept(WishState::Accepted, "after the update");
}

/// An update between the look at the release and the move would leave Ana on a version for the old one.
#[test]
fn an_update_meanwhile_does_not_leave_them_on_the_old_one() {
    let back_on_the_main_app = || {
        let stage = tried();
        let trials = stage.program();
        run(trials.yes(&ana(), &steps())).unwrap();
        run(trials.go_to(&ana(), &AppVersion::Main)).unwrap();
        stage.outside.forget();
        stage
    };
    let undisturbed = back_on_the_main_app();
    run(undisturbed.program().go_to(&ana(), &wish("steps"))).unwrap();
    let the_move = undisturbed.number_of("change_access");
    for (number, name) in undisturbed.outside.calls().iter().enumerate() {
        let why = format!("before call {number}, {name}");
        let stage = back_on_the_main_app();
        let here = stage.clone();
        stage.outside.before(number, move || here.update());
        let answer = run(stage.program().go_to(&ana(), &wish("steps")));
        if number <= the_move {
            assert_eq!(answer, Err(Problem::Changed), "{why}");
        }
        assert_eq!(*stage.row(&ana()).version(), AppVersion::Main, "{why}");
        stage.is_kept(WishState::Accepted, &why);
    }
}

/// The row only names the version of now, so nobody could know it any more.
#[test]
fn the_ledger_says_who_may_return() {
    let stage = tried();
    stage.lose_the_record_of_a_yes(Trouble::Lost);
    let trials = stage.program();
    assert_eq!(run(trials.go_to(&ana(), &AppVersion::Main)), Ok(()));
    assert_eq!(run(trials.tidy()), Ok(()));
    stage.is_kept(WishState::Accepted, "back before the yes was written down");
    assert_eq!(run(trials.go_to(&ana(), &wish("steps"))), Ok(()));

    // A yes in one tab, and back to the main app in another one.
    in_every_order(|order| {
        let stage = tried();
        let trials = stage.program();
        let (ana, steps) = (ana(), steps());
        let (yes, back) = (
            trials.yes(&ana, &steps),
            trials.go_to(&ana, &AppVersion::Main),
        );
        let (told, went) = both(&stage, order, yes, back);
        assert_eq!(went, Ok(()));
        assert_eq!(run(trials.tidy()), Ok(()));
        let saved = stage.outside.saved();
        if saved.contains(&(version("steps"), WishState::Accepted)) {
            stage.is_kept(WishState::Accepted, "once the ledger has said so");
        }
        match told {
            Ok(Stands::Accepted) => stage.is_kept(WishState::Accepted, "told that it is theirs"),
            Ok(Stands::Ended) => stage.is_ended(WishState::Refused, "told that it is over"),
            other => panic!("{other:?}"),
        }
    });
}
