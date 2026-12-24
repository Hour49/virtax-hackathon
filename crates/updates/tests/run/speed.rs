//! What goes wrong around the look at our server's speed (spec 05, "Is our server quick enough?").

use crate::stage::{GOOD, Now, Program, Stage, TEACHER, a_wish};
use std::sync::atomic::Ordering;
use yours_core::ports::updates::ReleaseError;
use yours_core::version::UpdateState;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::run;

/// The test of somebody's records does not know, and this happens at the same moment. It ends before the
/// round begins.
fn before_a_round(happens: impl FnOnce(&Stage) -> Box<dyn FnOnce() + Send>) -> (Stage, Program) {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().versions.is_empty() || stage.candidate("steps").is_none() {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    stage.trouble.records_unsure.store(1, Ordering::SeqCst);
    let happens = happens(&stage);
    *stage.trouble.meanwhile.lock().unwrap() = Some(happens);
    (stage, program)
}

fn is_given_back_and_goes_through(stage: &Stage, program: &Program) {
    let now = run(program.updates.go_on());
    assert!(matches!(now, Now::NotNow { .. }), "{now:?}");
    assert_eq!(stage.rounds("steps"), 0);
    assert_eq!(stage.worlds(), 0);
    assert_eq!(stage.record().state, UpdateState::Migrated);
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(program));
    assert_eq!(stage.uses("pupil-1"), "steps, new");
}

/// Anywhere else, a release that is gone ends the update. In the look it only means that nobody knows how
/// quick the server is.
#[test]
fn a_failure_in_the_look_does_not_stop_the_update() {
    let (stage, program) = before_a_round(|stage| {
        let releases = stage.releases.clone();
        Box::new(move || releases.faults.next((), ReleaseError::Missing))
    });
    is_given_back_and_goes_through(&stage, &program);
    assert_eq!(stage.speed_looks(TEACHER), 0);
}

/// They could be what makes the server slow. The page of the stage counts the worlds during the look.
#[test]
fn worlds_that_could_not_be_removed_are_gone_before_the_look() {
    let (stage, program) = before_a_round(|stage| {
        let fleet = stage.fleet.clone();
        Box::new(move || fleet.faults.next(FleetCall::Retire, FleetFault::Lost))
    });
    is_given_back_and_goes_through(&stage, &program);
    assert_eq!(stage.speed_looks(TEACHER), 1);
    assert_eq!(stage.fleet.faults.left(), 0);
}
