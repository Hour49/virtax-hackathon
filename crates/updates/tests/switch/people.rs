//! Where everybody goes. The main cases are in `stage::PEOPLE`; these are the ones that move while
//! the switch is on its way.

use crate::outside::Strange;
use crate::stage::{Going, Stage};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, ChangeError};
use yours_core::ports::updates::YesNotWritten;
use yours_core::serves::AppVersion;
use yours_core::version::WishState;
use yours_testkit::build::{person, version, wish};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::switch::Ended;

/// Plays a change while the last saves finish: the switch has begun, and the data still changes.
fn while_saves_finish(change: impl FnOnce(&Stage)) -> Stage {
    let stage = Stage::new();
    let program = stage.program(Places::default());
    let running = run(program.pages.gate.save());
    let mut switch = Going::new(program.switcher.switch(&stage.order));
    assert!(switch.go_on().is_none(), "it does not wait for the save");
    change(&stage);
    drop(running);
    assert_eq!(switch.go_on(), Some(Ok(Ended::NewRelease)));
    drop(switch);
    stage
}

#[test]
fn whoever_left_for_the_main_app_meanwhile_stays_there() {
    let stage = while_saves_finish(|stage| {
        let left = AccessChange::MoveTo(AppVersion::Main);
        stage.change("pupil-1", left).unwrap();
    });
    let access = &stage.access()[&person("pupil-1")];
    assert_eq!(*access.version(), AppVersion::Main);
}

#[test]
fn whoever_came_back_to_a_tested_version_meanwhile_goes_to_the_new_one() {
    let stage = while_saves_finish(|stage| {
        let main = AccessChange::MoveTo(AppVersion::Main);
        stage.change("pupil-1", main).unwrap();
        stage
            .change("pupil-1", AccessChange::MoveTo(wish("steps")))
            .unwrap();
    });
    let access = &stage.access()[&person("pupil-1")];
    assert_eq!(*access.version(), wish("steps-2"));
}

#[test]
fn whoever_said_yes_to_an_untested_version_meanwhile_gets_the_main_app() {
    let stage = while_saves_finish(|stage| {
        let trial = stage.access()[&person("pupil-5")]
            .stored_trial()
            .unwrap()
            .epoch;
        let yes = AccessChange::Accept {
            epoch: trial,
            copy_records: None,
        };
        stage.change("pupil-5", yes).unwrap();
        assert_eq!(*stage.access()[&person("pupil-5")].version(), wish("draft"));
    });
    let access = &stage.access()[&person("pupil-5")];
    assert_eq!(*access.version(), AppVersion::Main);
    // After the switch nothing else shows that they said yes, and the wish would end as refused.
    let draft = run(stage.ledger.version(&version("draft")));
    assert_eq!(draft.unwrap().unwrap().state, WishState::Accepted);
}

/// The same yes, and nobody can write it down. Then nothing was changed yet, and everybody goes on.
#[test]
fn a_yes_that_cannot_be_written_down_stops_the_switch() {
    let stage = Stage::new();
    let why = "a planned failure".to_owned();
    stage
        .yeses
        .faults
        .next((), YesNotWritten::NotStored { why });
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order));
    assert!(matches!(ended, Ok(Ended::OldRelease { .. })), "{ended:?}");
    assert!(!stage.check(&program));
    let calls = program.places.calls();
    for call in ["take a point", "migrate", "switch", "go back"] {
        assert!(!calls.contains(&call.to_owned()), "{call} in {calls:?}");
    }
}

#[test]
fn whoever_left_just_before_the_pause_stays_there_too() {
    let stage = Stage::new();
    *stage.strange.lock().unwrap() = Some(Strange::SomebodyMoves);
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order));
    assert_eq!(ended, Ok(Ended::NewRelease));
    let access = &stage.access()[&person("pupil-1")];
    assert_eq!(*access.version(), AppVersion::Main);
}

/// From the list of people to the switch, nobody can move. Otherwise the plan would be old.
#[test]
fn nobody_can_move_between_the_list_and_the_switch() {
    let mut refused = 0;
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.program(Places::ending_at(place));
        drop(Going::new(program.switcher.switch(&stage.order)).go_on());
        if program.places.passed() < place {
            break;
        }
        let calls = program.places.calls();
        if calls.iter().any(|call| call == "take a point")
            && !calls.contains(&"let saves in".into())
        {
            let main = AccessChange::MoveTo(AppVersion::Main);
            assert_eq!(stage.change("pupil-1", main), Err(ChangeError::GateClosed));
            refused += 1;
        }
    }
    assert!(refused > 0);
}
