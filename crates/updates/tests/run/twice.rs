//! The plain new app is compared with itself before any version is built. If a release shows a lucky number,
//! every wish would fail, and the AI would be asked to repair what it has not broken.

use crate::stage::{GOOD, How, NEW, Now, Program, Stage, Wish, a_wish, no_answer, our_failure};
use yours_core::ports::updates::Itself;
use yours_core::ports::versions::CheckError;
use yours_core::version::UpdateState;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::run;

const SCHOOL: [Wish; 2] = [
    a_wish("steps", &["pupil-1"], &[GOOD], None),
    // The person of the owner's check. Their version must not run instead of the plain new app.
    a_wish("notes", &["teacher-1"], &[GOOD], None),
];
const LOOK: &str = "the new app with itself";

fn before_the_new_app() -> (Stage, Program) {
    let stage = Stage::new(&SCHOOL);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Copied {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    (stage, program)
}

/// Not once for each version: that would be two worlds more each time, for the same answer.
#[test]
fn it_is_done_once_after_the_owners_checks_and_before_any_version() {
    let (stage, program) = before_the_new_app();
    assert_eq!(run(program.updates.go_on()), Now::GoOn);
    assert_eq!(stage.record().state, UpdateState::Migrated);
    assert_eq!(stage.asked(), ["the owner's check on main", LOOK]);
    assert_eq!(stage.builds.orders().len(), 0);
    assert_eq!(stage.worlds(), 0);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
    assert_eq!(stage.times_asked(LOOK), 1);
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// The owner hears the place, no version is built, and nobody is moved.
#[test]
fn a_new_app_that_differs_from_itself_stops_the_update() {
    let (stage, program) = before_the_new_app();
    let place = "journey all, step 2, on /messages".to_owned();
    let differs = Itself::Differs { why: place.clone() };
    stage.four_way.itself.next((), Ok(differs));
    let How::Stopped { why } = program.ends() else {
        panic!("it was switched");
    };
    assert!(why.contains(&place), "{why}");
    assert_ne!(why, place, "the owner has to hear what is wrong there");
    assert_eq!(stage.record().why_stopped, Some(why));
    assert!(!stage.check(&program));
    assert_eq!(stage.builds.orders().len(), 0);
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}

/// Nobody can be hostile in the plain new app, so waiting has no limit here.
#[test]
fn what_nobody_knows_is_no_verdict() {
    let why = || "a run was cut off".to_owned();
    let ways: [fn(String) -> Result<Itself, CheckError>; 3] = [
        |why| Ok(Itself::Unknown { why }),
        |_| Err(our_failure()),
        |_| Err(no_answer()),
    ];
    for says in ways {
        let (stage, program) = before_the_new_app();
        for _ in 0..5 {
            stage.four_way.itself.next((), says(why()));
            assert!(!program.why_not_now().is_empty());
            assert_eq!(stage.record().state, UpdateState::Copied);
            assert_eq!(stage.worlds(), 0, "both worlds are gone");
        }
        assert_eq!(program.goes_on(), Now::NoUpdate);
        assert!(stage.check(&program));
        assert_eq!(stage.uses("pupil-1"), "steps, new");
    }
}

/// With an empty list instead, the test would go on without them, and say that the new app is all right.
#[test]
fn it_waits_as_long_as_nobody_knows_who_is_in_the_journeys() {
    let (stage, program) = before_the_new_app();
    for _ in 0..5 {
        let faults = &stage.four_way.people_faults;
        faults.next(stage.record().to, our_failure());
        assert!(!program.why_not_now().is_empty());
        assert_eq!(faults.left(), 0, "it asked about another release");
        assert_eq!(stage.record().state, UpdateState::Copied);
        assert_eq!(stage.worlds(), 0);
        assert_eq!(stage.times_asked(LOOK), 0);
    }
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}

/// The owner reads why it does not go on.
#[test]
fn the_owner_hears_why_it_waits() {
    let (stage, program) = before_the_new_app();
    let why = "a run was cut off".to_owned();
    stage.four_way.itself.next((), Ok(Itself::Unknown { why }));
    assert!(program.why_not_now().contains("a run was cut off"));
}

/// The world of the owner's checks is there, and the next one is not.
#[test]
fn without_two_worlds_it_comes_again() {
    let (stage, program) = before_the_new_app();
    for fault in [
        FleetFault::Full,
        FleetFault::Lost,
        FleetFault::StillStarting,
    ] {
        stage.fleet.faults.next(FleetCall::CopyWorld, fault);
        program.why_not_now();
        assert_eq!(stage.record().state, UpdateState::Copied);
        assert_eq!(stage.times_asked(LOOK), 0);
    }
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}

fn cannot_be_used() -> CheckError {
    let why = "the owner's checks and journeys have too many steps".to_owned();
    CheckError::BadCheck { why }
}

/// Asking again would not change it, so the update ends. Before that, it tried again without an end.
#[test]
fn a_check_that_cannot_be_used_ends_the_update_and_the_owner_can_begin_again() {
    type Trouble = fn(&Stage);
    let ways: [Trouble; 2] = [
        |stage| stage.four_way.itself.next((), Err(cannot_be_used())),
        // One of the owner's checks itself, before the look at the new app next to itself.
        |stage| stage.checks.faults.next((), cannot_be_used()),
    ];
    for trouble in ways {
        let (stage, program) = before_the_new_app();
        trouble(&stage);
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
        assert_eq!(stage.record().state, UpdateState::Stopped);
        assert_eq!(stage.worlds(), 0, "a test world is left");
        assert!(stage.saves("pupil-1", "steps", "meanwhile"));
        let How::Stopped { why } = program.ends() else {
            panic!("it was switched");
        };
        assert!(why.contains("too many steps"), "{why}");
        assert_eq!(stage.record().why_stopped, Some(why));
        // Also that no copy, machine or point is left.
        assert!(!stage.check(&program));
        assert_eq!(stage.builds.orders().len(), 0, "a version was built");
        assert_eq!(stage.uses("pupil-1"), "steps, old");

        stage.begins(&program);
        assert_eq!(program.goes_on(), Now::NoUpdate);
        // `Stage::check` is about one update, and these are two.
        assert_eq!(stage.live_release().as_str(), NEW);
        stage.nothing_is_left();
        assert_eq!(stage.uses("pupil-1"), "steps, new");
        assert!(stage.has("pupil-1", "steps", "meanwhile"));
    }
}
