//! A yes in the last moment before the switch.

use crate::stage::{GOOD, How, Program, Stage, a_wish};
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::updates::YesNotWritten;
use yours_core::serves::World;
use yours_core::version::{UpdateState, WishState};
use yours_testkit::build::{person, school_time, version};
use yours_testkit::run;

/// "pupil-5" tries "late", and says yes when the tests are over and the pages are not held yet. The
/// ledger does not know it.
fn says_yes_late() -> (Stage, Program) {
    let stage = Stage::new(&[
        a_wish("late", &[], &[GOOD], None),
        a_wish("steps", &["pupil-1"], &[GOOD], None),
    ]);
    stage.change_version("late", |record| {
        record.state = WishState::Trying;
        record.author = person("pupil-5");
    });
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != UpdateState::Ready {
        run(program.updates.go_on());
    }
    let trial = AccessChange::StartTrial {
        version: version("late"),
        until: school_time().plus(3600),
    };
    stage.change("pupil-5", trial);
    let says_yes = |live: &yours_testkit::live::FakeLive| {
        let (world, who) = (World::Live, person("pupil-5"));
        let access = run(live.access(&world, &who)).unwrap().unwrap();
        let yes = AccessChange::Accept {
            epoch: access.stored_trial().unwrap().epoch,
            copy_records: None,
        };
        run(live.change_access(&world, &who, &yes, school_time())).unwrap();
    };
    *program.pages.last_moment.lock().unwrap() = Some(Box::new(says_yes));
    (stage, program)
}

/// Nobody has tested it with the new release, so they get the main app. The wish is kept, and the next
/// update carries it over.
#[test]
fn a_yes_in_the_last_moment_is_kept() {
    let (stage, program) = says_yes_late();
    assert_eq!(program.ends(), How::Switched);
    assert!(stage.check(&program));
    assert_eq!(stage.uses("pupil-5"), "main");
    assert_eq!(stage.uses("pupil-1"), "steps, new");
    let late = stage.version("late");
    assert_eq!(late.state, WishState::Accepted);
    assert!(late.build.is_some());
    assert!(
        late.cannot_start,
        "nobody knows if it works with the new data"
    );
}

#[test]
fn a_yes_that_cannot_be_written_down_stops_the_update() {
    let (stage, program) = says_yes_late();
    let why = "a planned failure".to_owned();
    stage
        .yeses
        .faults
        .next((), YesNotWritten::NotStored { why });
    let How::Stopped { why } = program.ends() else {
        panic!("it was switched");
    };
    assert!(why.contains("yes"), "{why}");
    assert!(!stage.check(&program));
    // They have what they said yes to, and can go on with it.
    assert_eq!(stage.uses("pupil-5"), "late, old");
    assert_eq!(stage.uses("pupil-1"), "steps, old");
    assert!(!stage.version("late").cannot_start);
}
