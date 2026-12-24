//! The old machines and points: when they may go. And two calls at once.

use crate::stage::{Going, Stage};
use yours_core::operation::RunError;
use yours_core::ports::fleet::{Fleet, Retire};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::platform::Points;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::{person, point, version, wish};
use yours_testkit::fleet::{FleetCall, FleetFault, private};
use yours_testkit::places::Places;
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;
use yours_updates::switch::Ended;

fn calls(stage: &Stage) -> Vec<String> {
    let program = stage.program(Places::default());
    assert_eq!(
        run(program.switcher.switch(&stage.order)),
        Ok(Ended::NewRelease)
    );
    program.places.calls()
}

/// The order of spec 05. Where nothing is said about two steps, nothing is asked.
#[test]
fn every_step_has_its_place() {
    let calls = calls(&Stage::new());
    let first = |name: &str| calls.iter().position(|call| call == name).unwrap();
    let order = [
        "lease",
        "hold pages",
        "pause saves",
        "write down yeses",
        "the time begins",
        "take a point",
        "point is ready",
        "migrate",
        "switch",
        "let saves in",
        "let pages in",
        "retire",
    ];
    for two in order.windows(2) {
        assert!(first(two[0]) < first(two[1]), "{two:?} in {calls:?}");
    }
    assert!(first("switch") < first("remove the point"), "{calls:?}");
}

/// People wait at the gate. They don't have to wait for the clearing up too.
#[test]
fn clearing_up_that_fails_keeps_nobody_out() {
    for retires in [true, false] {
        let stage = Stage::new();
        // It may try again, but not for ever.
        for _ in 0..20 {
            if retires {
                stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
            } else {
                let fault = PlatformFault::NotNow;
                stage.platform.faults.next(PlatformCall::RemovePoint, fault);
            }
        }
        let program = stage.program(Places::default());
        let ended = run(program.switcher.switch(&stage.order)).unwrap();
        assert!(matches!(ended, Ended::NotOver { .. }), "{ended:?}");
        assert!(stage.is_switched());
        assert!(!program.pages.gate.is_closed(), "people wait");
        // After a restart too, while it goes on failing.
        let program = stage.restart(Places::default());
        let ended = run(program.switcher.recover()).unwrap();
        assert!(matches!(ended, Some(Ended::NotOver { .. })), "{ended:?}");
        assert!(!program.pages.gate.is_closed(), "people wait");

        while stage.fleet.faults.left() + stage.platform.faults.left() > 0 {
            let nothing = Retire::Machines(version("nobodys"));
            drop(run(stage.fleet.retire(&nothing)));
            drop(run(Points::remove(&*stage.platform, &point("no-point"))));
        }
        assert!(stage.check(&stage.repair()));
    }
}

#[test]
fn nothing_old_goes_before_the_switch_is_certain() {
    for place in 1.. {
        let stage = Stage::new();
        let program = stage.program(Places::ending_at(place));
        drop(Going::new(program.switcher.switch(&stage.order)).go_on());
        if program.places.passed() < place {
            break;
        }
        if !stage.is_switched() {
            let calls = program.places.calls();
            assert!(!calls.contains(&"retire".into()), "{calls:?}");
            assert!(!calls.contains(&"remove the point".into()), "{calls:?}");
        }
    }
}

/// They stay on the old version, with a new epoch: another fork, from the same clean point.
#[test]
fn whoever_stays_on_an_old_version_gets_a_fresh_fork_of_it() {
    let stage = Stage::new();
    calls(&stage);
    let access = stage.access()[&person("pupil-3")].clone();
    let AppVersion::Wish(notes) = access.version() else {
        panic!("{access:?}");
    };
    assert_eq!(notes.as_str(), "notes");
    let fork = private(notes, &person("pupil-3"), access.epoch());
    assert!(!stage.machines().contains(&fork));
    drop(run(stage.fleet.lease(&World::Live, &fork)).unwrap());
}

/// They are back before the old machines went, because that failed. Then only the fork from before goes.
#[test]
fn a_fork_that_somebody_uses_now_is_never_touched() {
    let stage = Stage::new();
    for _ in 0..20 {
        stage.fleet.faults.next(FleetCall::Retire, FleetFault::Lost);
    }
    let program = stage.program(Places::default());
    let ended = run(program.switcher.switch(&stage.order)).unwrap();
    assert!(matches!(ended, Ended::NotOver { .. }), "{ended:?}");
    let access = stage.access()[&person("pupil-3")].clone();
    let fork = private(&version("notes"), &person("pupil-3"), access.epoch());
    let lease = || run(stage.fleet.lease(&World::Live, &fork)).unwrap();
    let machine = lease().machine().clone();
    let of_notes = || {
        let all = stage.machines().into_iter();
        all.filter(|serves| serves.app_version() == wish("notes"))
            .count()
    };
    assert_eq!(of_notes(), 2);
    while stage.fleet.faults.left() > 0 {
        let nothing = Retire::Machines(version("nobodys"));
        drop(run(stage.fleet.retire(&nothing)));
    }
    assert!(stage.check(&stage.repair()));
    assert_eq!(of_notes(), 1);
    assert_eq!(*lease().machine(), machine);
}

/// The new main app was only made ready. Nobody uses it yet, so it may fall asleep.
#[test]
fn no_machine_is_held_after_the_switch() {
    let stage = Stage::new();
    calls(&stage);
    let rows = run(stage.ledger.machines()).unwrap();
    for row in rows {
        assert_eq!(stage.fleet.open_leases(&row.id), 0, "{row:?}");
    }
}

/// `recover` can come while the switch waits for the last saves. It must not open the gate.
#[test]
fn a_repair_leaves_a_running_switch_alone() {
    let stage = Stage::new();
    let program = stage.program(Places::default());
    let running = run(program.pages.gate.save());
    let mut switch = Going::new(program.switcher.switch(&stage.order));
    assert!(switch.go_on().is_none());
    assert_eq!(
        run(program.switcher.recover()),
        Err(RunError::AlreadyRunning)
    );
    assert!(program.pages.gate.is_closed());
    drop(running);
    assert_eq!(switch.go_on(), Some(Ok(Ended::NewRelease)));
    assert!(stage.check(&program));
}

/// The same as a crash, but the program goes on, and its gate stays closed until somebody opens it.
#[test]
fn a_switch_that_is_dropped_is_ended_later() {
    let stage = Stage::new();
    let program = stage.program(Places::default());
    let running = run(program.pages.gate.save());
    let mut switch = Going::new(program.switcher.switch(&stage.order));
    assert!(switch.go_on().is_none());
    drop(switch);
    assert!(program.pages.gate.is_closed());
    let ended = run(program.switcher.recover());
    assert!(
        matches!(ended, Ok(Some(Ended::OldRelease { .. }))),
        "{ended:?}"
    );
    drop(running);
    assert!(!stage.check(&program));
}
