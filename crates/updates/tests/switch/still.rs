//! The machine of the live database stands still while its point is taken, so that the disk and the memory in
//! the point are of one moment. Nothing may leave it like that.

use crate::stage::{Going, Program, Stage};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::{Hangs, Places};
use yours_testkit::platform::{PlatformCall, PlatformFault, Strange};
use yours_testkit::run;
use yours_updates::switch::Ended;

/// The calls that need an answer from the live database.
const ASKS: [&str; 6] = [
    "live",
    "gate",
    "pause saves",
    "migrate",
    "switch",
    "let saves in",
];

fn first(calls: &[String], names: &[&str]) -> Option<usize> {
    calls.iter().position(|call| names.contains(&call.as_str()))
}

fn switches(stage: &Stage, places: Places) -> (Program, Ended) {
    let program = stage.program(places);
    let ended = run(program.switcher.switch(&stage.order)).unwrap();
    (program, ended)
}

#[test]
fn the_point_is_of_one_moment() {
    let stage = Stage::new();
    let (program, ended) = switches(&stage, Places::default());
    assert_eq!(ended, Ended::NewRelease);
    assert_eq!(stage.database.of_one_moment(), [true]);
    assert!(stage.check(&program));
    let calls = program.places.calls();
    let order = [
        // It reads the database, so it comes before.
        "write down yeses",
        "the time begins",
        "stand still",
        "take a point",
        "point is ready",
        "go on",
        "migrate",
    ];
    let order = order.map(|name| first(&calls, &[name]).unwrap_or_else(|| panic!("no {name:?}")));
    assert!(order.is_sorted(), "{calls:?}");
}

#[test]
fn the_old_release_goes_on_from_a_point_of_one_moment() {
    let stage = Stage::new();
    stage
        .live
        .faults
        .next(LiveCall::Migrate, LiveFault::Refuses);
    let (program, ended) = switches(&stage, Places::default());
    assert!(matches!(ended, Ended::OldRelease { .. }), "{ended:?}");
    assert_eq!(stage.times_back(), 1);
    assert_eq!(stage.database.of_one_moment(), [true]);
    assert!(!stage.check(&program));
}

/// Nobody else wakes the machine. If the way back asked the database first, it would never end.
#[test]
fn a_program_that_ended_in_the_pause_lets_the_machine_go_on_first() {
    let mut in_the_pause = 0;
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.program(Places::ending_at(place));
        drop(Going::new(program.switcher.switch(&stage.order)).go_on());
        if program.places.passed() < place {
            break;
        }
        if !stage.database.stands_still() {
            continue;
        }
        in_the_pause += 1;
        let program = stage.restart(Places::default());
        let ended = run(program.switcher.recover());
        assert!(
            matches!(ended, Ok(Some(Ended::OldRelease { .. }))),
            "{place}: {ended:?}"
        );
        let calls = program.places.calls();
        let goes_on = first(&calls, &["go on"]).unwrap();
        assert!(Some(goes_on) < first(&calls, &ASKS), "{place}: {calls:?}");
        assert_eq!(stage.times_back(), 0);
        assert!(!stage.check(&program));
    }
    // After the pause; around the point, and around the wait for it.
    assert!(in_the_pause >= 5, "{in_the_pause} ends in the pause");
}

/// virtax can say no, or not answer. That is no reason to leave people without their app.
#[test]
fn a_pause_that_goes_wrong_leaves_nothing_still() {
    use PlatformFault::{Lost, LostButDone, NotNow, Refused};
    for call in [PlatformCall::Pause, PlatformCall::Resume] {
        for fault in [NotNow, Refused, Lost, LostButDone] {
            let stage = Stage::new();
            stage.platform.faults.next(call, fault);
            let (program, ended) = switches(&stage, Places::default());
            let what = format!("{call:?}, {fault:?}");
            assert_eq!(stage.platform.faults.left(), 0, "{what}: nobody asked");
            assert!(!matches!(ended, Ended::NotOver { .. }), "{what}: {ended:?}");
            let switched = stage.check(&program);
            assert!(!switched || call == PlatformCall::Resume, "{what}");
        }
    }
}

/// The time for the point can be over by then. Whoever gives up on a machine that may still stand still has nobody
/// to go back to.
#[test]
fn the_time_does_not_cut_off_the_going_on() {
    for when in [Hangs::Before, Hangs::After] {
        let stage = Stage::new();
        let program = stage.program(Places::hanging_at("go on", when));
        let mut switch = Going::new(program.switcher.switch(&stage.order));
        let ended = switch.go_on();
        assert!(ended.is_none(), "{when:?}: {ended:?}");
        assert!(program.places.is_hanging());
        assert!(program.pages.gate.is_closed());
        drop(switch);
        assert!(!stage.check(&stage.repair()));
    }
}

/// As long as the machine stands still, nobody is let in, and the next repair wakes it.
#[test]
fn a_machine_that_does_not_go_on_is_asked_again() {
    let stage = Stage::new();
    for _ in 0..3 {
        let (call, fault) = (PlatformCall::Resume, PlatformFault::NotNow);
        stage.platform.faults.next(call, fault);
    }
    let (program, ended) = switches(&stage, Places::default());
    assert!(matches!(ended, Ended::NotOver { .. }), "{ended:?}");
    assert!(stage.database.stands_still());
    assert!(program.pages.gate.is_closed(), "people are let in");
    stage.platform.faults.forget();
    let ended = run(program.switcher.recover());
    assert!(
        matches!(ended, Ok(Some(Ended::OldRelease { .. }))),
        "{ended:?}"
    );
    assert!(!stage.check(&program));
}

/// Its answer was lost, and the machine still ran when the way back looked. Then it stood still after all.
#[test]
fn a_pause_that_comes_late_is_noticed() {
    let stage = Stage::new();
    let pause = PlatformCall::Pause;
    stage.platform.strange.next(pause, Strange::Late);
    let platform = stage.platform.clone();
    let late = Places::meanwhile("let saves in", 1, move || platform.late_things_appear());
    let (program, _) = switches(&stage, late);
    assert_eq!(stage.platform.strange.left(), 0, "nobody asked");
    let ended = run(program.switcher.recover());
    assert!(
        !matches!(ended, Ok(Some(Ended::NotOver { .. }))),
        "{ended:?}"
    );
    assert!(!stage.check(&program));
}
