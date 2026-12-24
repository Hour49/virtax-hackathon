//! What the tests in `tests/copy` leave open: two cut-off operations at once, calls that meet before
//! the ledger knows of them, and the state in the middle of the way back. It uses their stage.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod back;
mod first_database;
#[allow(dead_code)]
#[path = "../copy/outside.rs"]
mod outside;
mod school_machine;
#[allow(dead_code)]
#[path = "../copy/stage.rs"]
mod stage;

use outside::{Going, Strange};
use stage::{Program, Stage, app, serves, the_update};
use yours_core::ids::PointId;
use yours_core::ports::fleet::Fleet;
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::Gate;
use yours_testkit::build::{operation, release};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::run;
use yours_updates::copy::{Recovered, SchoolFailed, WorldFailed};

fn school(program: &Program, id: &str) -> Result<PointId, SchoolFailed> {
    run(program.copier.school(&release("release-2"), &operation(id)))
}

/// The program ends while it makes a school, and its machine is there.
fn cut_off_a_school(stage: &Stage) {
    let program = stage.start(Places::hanging_at("take a point", Hangs::Before));
    let (id, first) = (release("release-2"), operation("school-1"));
    assert!(
        Going::new(program.copier.school(&id, &first))
            .go_on()
            .is_none()
    );
}

/// A school and a copy were cut off, and nobody can save.
fn two_cut_off() -> Stage {
    for place in 1.. {
        let stage = Stage::new();
        cut_off_a_school(&stage);
        let program = stage.start(Places::ending_at(place));
        let (update, id) = (the_update(), operation("copy-1"));
        drop(Going::new(program.copier.take(&update, &id)).go_on());
        if stage.gate() == Gate::Closed {
            assert_eq!(run(stage.ledger.open_operations()).unwrap().len(), 2);
            return stage;
        }
        assert!(program.places.passed() >= place, "saving was never paused");
    }
    unreachable!()
}

/// Removing a school takes a while, and people wait for the other one.
#[test]
fn saving_goes_on_before_a_school_is_cleared_up() {
    let stage = two_cut_off();
    let program = stage.start(Places::default());
    assert_eq!(run(program.copier.recover()), Ok(Recovered::Ended));
    let calls = program.places.calls();
    let place = |name: &str| calls.iter().position(|call| call == name).unwrap();
    assert!(
        place("let saves in") < place("remove a school"),
        "{calls:?}"
    );
    stage.check(&program);
    assert_eq!(stage.left(), [].into());
}

/// Otherwise `control` would stop asking while nobody can save.
#[test]
fn a_copy_that_is_not_over_is_the_answer_although_the_school_is() {
    let stage = two_cut_off();
    for _ in 0..2 {
        stage.live.faults.next(LiveCall::OpenGate, LiveFault::Fails);
    }
    let program = stage.start(Places::default());
    let recovered = run(program.copier.recover());
    assert!(
        matches!(recovered, Ok(Recovered::NotOver { .. })),
        "{recovered:?}"
    );
    assert_eq!(stage.gate(), Gate::Closed);
    // The school did not have to wait for it.
    assert_eq!(run(stage.ledger.open_operations()).unwrap().len(), 1);
    assert_eq!(run(program.copier.recover()), Ok(Recovered::Ended));
    stage.check(&program);
}

/// Clearing up this "world" would cut off and remove the live database.
#[test]
fn a_world_with_the_live_database_is_left_alone() {
    let stage = Stage::new();
    let program = stage.start(Places::default());
    stage.takes(&program);
    *stage.strange.lock().unwrap() = Some(Strange::NamesTheLiveOne);
    let made = run(program.copier.world(&the_update(), &stage.app, &serves()));
    assert_eq!(made.err(), Some(WorldFailed::NotACopy));
    let calls = program.places.calls();
    for call in ["retire", "disconnect", "connect"] {
        assert!(!calls.contains(&call.to_owned()), "{calls:?}");
    }
    stage.check(&program);
}

/// The first one has asked the ledger and has not written anything into it yet.
#[test]
fn two_schools_that_begin_at_once_make_one() {
    let stage = Stage::new();
    let program = stage.start(Places::hanging_at("list points", Hangs::Before));
    let (id, first) = (release("release-2"), operation("school-1"));
    let mut making = Going::new(program.copier.school(&id, &first));
    assert!(making.go_on().is_none());
    assert_eq!(run(stage.ledger.open_operations()), Ok(vec![]));
    assert_eq!(school(&program, "school-2"), Err(SchoolFailed::Busy));
    drop(making);
    // Nothing was begun, so there is nothing to end.
    let point = school(&program, "school-3").unwrap();
    assert_eq!(stage.left(), [point.to_string()].into());
}

/// The next program does not know of it by itself. The ledger does.
#[test]
fn no_school_begins_before_the_one_that_was_cut_off_is_ended() {
    let stage = Stage::new();
    cut_off_a_school(&stage);
    let program = stage.start(Places::default());
    assert_eq!(school(&program, "school-2"), Err(SchoolFailed::Busy));
    let calls = program.places.calls();
    assert!(!calls.contains(&"make a school".to_owned()), "{calls:?}");
    assert_eq!(run(program.copier.recover()), Ok(Recovered::Ended));
    let point = school(&program, "school-3").unwrap();
    assert_eq!(stage.left(), [point.to_string()].into());
}

/// An update that is called off before its release has a base leaves no school behind.
#[test]
fn a_school_goes_without_a_base_and_stays_with_one() {
    for has_base in [false, true] {
        let stage = Stage::new();
        let program = stage.start(Places::default());
        let point = school(&program, "school-1").unwrap();
        let id = release("release-2");
        if has_base {
            run(stage.fleet.build_base(&id, &app("b"), &point)).unwrap();
        }
        for _ in 0..2 {
            assert_eq!(run(program.copier.drop_school(&id)), Ok(()));
            let is_there = stage.left().iter().any(|one| one.contains(point.as_str()));
            assert_eq!(is_there, has_base);
        }
    }
}
