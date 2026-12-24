//! The plain new app next to itself, with people of the owner's journeys.

use crate::stage::{GOOD, Now, Stage, a_wish};
use yours_core::version::UpdateState;
use yours_testkit::build::person;
use yours_testkit::run;

/// Our own list is wrong, so no release is at fault, and the owner can still stop it.
#[test]
fn a_journey_of_somebody_who_is_not_there_waits_and_says_why() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let people = &stage.four_way.people;
    people.lock().unwrap().insert(person("nobody-we-know"));
    let program = stage.program();
    stage.begins(&program);
    for _ in 0..3 {
        let why = program.why_not_now();
        assert!(why.contains("not in the copy"), "{why}");
        assert_eq!(stage.record().state, UpdateState::Copied);
        assert_eq!(stage.worlds(), 0);
        assert_eq!(stage.builds.orders().len(), 0);
    }
    people.lock().unwrap().remove(&person("nobody-we-know"));
    assert_eq!(program.goes_on(), Now::NoUpdate);
    assert!(stage.check(&program));
}

/// The worlds of the first look are gone, and the update can be stopped while it waits.
#[test]
fn the_owner_can_stop_while_it_waits() {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let people = &stage.four_way.people;
    people.lock().unwrap().insert(person("nobody-we-know"));
    let program = stage.program();
    stage.begins(&program);
    program.why_not_now();
    assert_eq!(run(program.updates.stop("I changed my mind")), Ok(()));
    program.ends();
    assert!(!stage.check(&program));
    assert_eq!(stage.uses("pupil-1"), "steps, old");
}
