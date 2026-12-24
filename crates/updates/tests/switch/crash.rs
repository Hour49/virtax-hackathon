//! The program ends at every place, and again during the repair.

use crate::stage::{Going, Stage, outcome};
use yours_core::operation::{Operation, OperationState};
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::ReleaseState;
use yours_core::serves::World;
use yours_testkit::build::operation;
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::switch::Ended;

/// What goes wrong in the first program besides its end.
const TROUBLE: [&[(LiveCall, LiveFault)]; 6] = [
    &[],
    // It goes back while the program ends.
    &[(LiveCall::Migrate, LiveFault::Refuses)],
    // The same, and the switch could come again if the program did not end.
    &[(LiveCall::Migrate, LiveFault::Fails)],
    &[(LiveCall::Switch, LiveFault::Fails)],
    &[(LiveCall::Switch, LiveFault::Lost)],
    // The switch is still being saved when the program ends.
    &[(LiveCall::Switch, LiveFault::Late)],
];

fn stage(trouble: &[(LiveCall, LiveFault)]) -> Stage {
    let stage = Stage::new();
    for (call, fault) in trouble {
        stage.live.faults.next(*call, *fault);
    }
    stage
}

/// The first program, which ends at this place. `false`: it came to its end before.
fn first(stage: &Stage, place: usize) -> bool {
    let program = stage.program(Places::ending_at(place));
    let ended = outcome(Going::new(program.switcher.switch(&stage.order)).go_on());
    program.places.passed() >= place || {
        assert!(ended.is_some(), "it waits for something");
        false
    }
}

#[test]
fn an_end_at_any_place_leaves_the_old_state_or_the_new_one() {
    for trouble in TROUBLE {
        let (mut old, mut new) = (0, 0);
        for place in 1.. {
            let stage = stage(trouble);
            if !first(&stage, place) {
                break;
            }
            let program = stage.repair();
            if stage.check(&program) {
                new += 1
            } else {
                old += 1
            }
        }
        eprintln!("{trouble:?}: {old} times the old state, {new} times the new one");
        assert!(old > 0);
        let can_switch = matches!(trouble, [] | [(_, LiveFault::Late)]);
        assert_eq!(new > 0, can_switch, "{trouble:?}");
    }
}

#[test]
fn a_second_end_during_the_repair_changes_nothing_about_that() {
    std::thread::scope(|threads| {
        for trouble in &TROUBLE[..4] {
            for start in 1..=4 {
                threads.spawn(move || {
                    let all = (start..).step_by(4);
                    for _ in all.take_while(|place| ends_twice(trouble, *place)) {}
                });
            }
        }
    });
}

/// The second end is at every place of the repair. `false`: there is no such first place.
fn ends_twice(trouble: &[(LiveCall, LiveFault)], place: usize) -> bool {
    for second in 1.. {
        let stage = stage(trouble);
        if !first(&stage, place) {
            return false;
        }
        let program = stage.restart(Places::ending_at(second));
        let ended = Going::new(program.switcher.recover()).go_on();
        let was_switched = stage.is_switched();
        if program.places.passed() < second {
            assert!(matches!(ended, Some(Ok(_))), "{ended:?}");
            break;
        }
        let program = stage.repair();
        assert_eq!(stage.check(&program), was_switched, "it turned round");
    }
    true
}

#[test]
fn a_repair_that_fails_can_be_repeated() {
    // Before the switch, with everything that the way back needs; and right after it.
    for (call, fault) in [
        (LiveCall::Live, LiveFault::Lost),
        (LiveCall::Live, LiveFault::Fails),
        (LiveCall::OpenGate, LiveFault::Lost),
        (LiveCall::OpenGate, LiveFault::Fails),
        (LiveCall::OpenGate, LiveFault::LostButDone),
        (LiveCall::OpenGate, LiveFault::Late),
    ] {
        for place in 1.. {
            let stage = Stage::new();
            if !first(&stage, place) {
                break;
            }
            stage.live.faults.next(call, fault);
            let program = stage.restart(Places::default());
            let _ = run(program.switcher.recover());
            let program = stage.repair();
            // The planned fault may be left, if nobody asked. It must not hit the check.
            while stage.live.faults.left() > 0 {
                if call == LiveCall::Live {
                    drop(run(stage.live.live(&World::Live)));
                } else {
                    drop(run(stage.live.open_gate(&World::Live)));
                }
            }
            stage.check(&program);
        }
    }
}

#[test]
fn a_start_without_a_switch_lets_pages_in() {
    let stage = Stage::new();
    let program = stage.restart(Places::default());
    assert_eq!(run(program.switcher.recover()), Ok(None));
    assert!(!program.pages.gate.is_closed());
    assert_eq!(stage.access(), stage.before);
    let calls = program.places.calls();
    let harmless = ["live", "gate", "let pages in"];
    assert!(
        calls.iter().all(|call| harmless.contains(&call.as_str())),
        "{calls:?}"
    );
}

/// The fleet and the wishes have operations too, and end them themselves.
#[test]
fn the_operations_of_others_are_left_alone() {
    let stage = Stage::new();
    let other = Operation {
        id: operation("somebody-elses"),
        kind: "fleet/make".to_owned(),
        input: serde_json::json!({}),
        steps: vec![],
        state: OperationState::Open,
    };
    run(stage.ledger.add_operation(&other)).unwrap();
    let program = stage.restart(Places::default());
    assert_eq!(run(program.switcher.recover()), Ok(None));
    assert!(!program.pages.gate.is_closed());
    assert_eq!(run(stage.ledger.open_operations()), Ok(vec![other]));
}

#[test]
fn a_start_after_a_finished_switch_lets_pages_in_and_does_nothing_twice() {
    let stage = Stage::new();
    let program = stage.program(Places::default());
    assert_eq!(
        run(program.switcher.switch(&stage.order)),
        Ok(Ended::NewRelease)
    );
    let program = stage.repair();
    assert!(stage.check(&program));
}
