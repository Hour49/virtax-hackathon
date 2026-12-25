//! The wish below gets another build while a new wish on it is made: an update has switched, say. This build has another
//! page. "Try it" says later that the app has changed (`accept/tests/on_a_wish.rs`).

use super::code::checked;
use super::on_a_wish::{TWO_BLOCKS, on_two_wishes_with, third};
use super::runs::{Setup, wish};
use super::support::NOTHING;
use crate::build::{End, No, NotYet};
use yours_core::operation::StepState;
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::model::ModelError;
use yours_core::version::{Build, WishState};
use yours_testkit::build::{operation, version, wish as version_of};
use yours_testkit::run;

const OTHER: &str = "CHANGE 1\nNEW pages/other.php\nCONTENT\nother\nEND\nDONE";
/// The page that `second` has made, and the one of `OTHER`.
const BOTH: &str = "CHANGE 1\nNEW pages/second.php\nCONTENT\nsecond\nEND\nNEW pages/other.php\nCONTENT\nother\nEND\nDONE";

/// The new wish stands on `second`. The other build of that one is there, and its row does not have it yet.
fn stage() -> (Setup, Build) {
    let mut setup = on_two_wishes_with(TWO_BLOCKS);
    let other = another_build(&mut setup, "again", OTHER);
    (setup, other)
}

/// Of `second`, with this change.
fn another_build(setup: &mut Setup, id: &str, change: &str) -> Build {
    let machines = &setup.fakes.machines;
    let other = machines.add_version(id, version_of("first"), "release-1", change);
    let check = setup.record(&version("second")).build.unwrap().check;
    setup.fakes.nothing_is_ours();
    let other = other.build.unwrap();
    Build { check, ..other }
}

fn is_built_again(setup: &Setup, other: Build) {
    let machines = &setup.fakes.machines;
    machines.change_version("second", |row| row.build = Some(other));
}

/// The AI got the files of the first build, and so has every test world: also a page that the other one does not name.
#[test]
fn a_first_build_goes_on_with_what_its_first_step_has_seen() {
    let worlds = |setup: &Setup| {
        let worlds = setup.fakes.machines.worlds().into_iter();
        let worlds = worlds.map(|world| (world.from, world.written));
        worlds.collect::<Vec<_>>()
    };
    let (undisturbed, _) = stage();
    let made = checked(undisturbed.start_with(third()));
    // Two runs without the wish and six with it, and then one without each of its two blocks.
    for after_run in [1, 2, 3, 8] {
        let (setup, other) = stage();
        setup.after_run(after_run, move |setup| is_built_again(setup, other));
        let end = setup.start_with(third());
        assert_eq!(checked(end), made, "after run {after_run}");
        assert_eq!(
            worlds(&setup),
            worlds(&undisturbed),
            "after run {after_run}"
        );
    }
}

/// Then nothing says which files the first step had from the wishes below, and those of the other build are not they.
#[test]
fn a_wish_of_an_older_program_ends_if_the_wish_below_has_another_build() {
    let (setup, other) = stage();
    ends_with(&setup, other);
}

/// Each file that the other build names is there as it was, so the files alone look right. But the AI would read a page that
/// nobody gets any more.
#[test]
fn a_wish_of_an_older_program_ends_if_the_other_build_has_a_page_less() {
    let (mut setup, other) = stage();
    let both = another_build(&mut setup, "both", BOTH);
    is_built_again(&setup, both);
    ends_with(&setup, other);
}

/// An older program has begun the wish, and then `second` gets this build. Nobody pays for a question.
fn ends_with(setup: &Setup, other: Build) {
    setup.fakes.model.faults.next((), ModelError::Busy);
    let end = setup.start_with(third());
    assert!(matches!(end, Err(NotYet::Later { .. })), "{end:?}");

    let (ledger, id) = (&setup.fakes.ledger, operation("notes"));
    let kept = run(ledger.operation(&id)).unwrap().unwrap();
    let StepState::Done(mut said) = kept.steps[0].state.clone() else {
        panic!("{kept:?}")
    };
    let start = said["app"].as_object_mut().unwrap().remove("start");
    assert!(start.is_some(), "{said}");
    run(ledger.set_step(&id, 0, &StepState::Done(said))).unwrap();
    is_built_again(setup, other);

    assert_eq!(setup.go_on(), Ok(End::No(No::Updated)));
    assert_eq!(setup.fakes.model.spent_micro_dollars(), 0);
    assert_eq!(setup.fakes.machines.worlds().len(), 0);
    let state = setup.record(&wish().version).state;
    assert_eq!(state, WishState::NotBuilt);
    assert_eq!(setup.fakes.left(), NOTHING);
}
