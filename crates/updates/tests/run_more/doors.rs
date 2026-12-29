//! After "not now", only the next piece lets in whoever waits at a closed door. So the run says if somebody may wait
//! (spec 05, "Who calls the run").

use crate::stage::{GOOD, Now, Program, Stage, a_wish};
use yours_core::operation::{Operation, OperationState};
use yours_core::ports::ledger::OperationLog;
use yours_core::ports::live::Gate;
use yours_core::serves::World;
use yours_core::version::UpdateState;
use yours_testkit::build::operation;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::live::{LiveCall, LiveFault};
use yours_testkit::run;

/// An update that has come as far as this.
fn an_update_in(state: UpdateState) -> (Stage, Program) {
    let stage = Stage::new(&[a_wish("steps", &["pupil-1"], &[GOOD], None)]);
    let program = stage.program();
    stage.begins(&program);
    while stage.record().state != state {
        assert_eq!(run(program.updates.go_on()), Now::GoOn);
    }
    (stage, program)
}

/// The doors themselves say it, and not the ledger.
fn is_a_door_closed(stage: &Stage, program: &Program) -> bool {
    let (database, router) = (stage.live.point(&World::Live), &program.pages.gate);
    database.unwrap().gate() == Gate::Closed || router.holds_saves() || router.is_closed()
}

/// The update goes on to its end. So often a door was closed after "not now", and the run has said so each time.
fn closed_after_not_now(stage: &Stage, program: &Program) -> usize {
    let mut closed = 0;
    for _ in 0..200 {
        let now = run(program.updates.go_on());
        let says = run(program.updates.keeps_people_waiting());
        if now == Now::NoUpdate {
            assert_eq!(says, Ok(false), "nothing is left to let them in");
            return closed;
        }
        if matches!(now, Now::NotNow { .. }) && is_a_door_closed(stage, program) {
            assert_eq!(says, Ok(true), "{now:?}");
            closed += 1;
        }
    }
    panic!("it never comes to an end");
}

/// The live database fails a few times, at any call of a copy or of a switch.
#[test]
fn whoever_waits_after_not_now_is_never_forgotten() {
    let calls = [
        LiveCall::Live,
        LiveCall::Gate,
        LiveCall::CloseGate,
        LiveCall::OpenGate,
        LiveCall::Migrate,
        LiveCall::Switch,
    ];
    // The next piece takes the copy, or switches.
    for state in [UpdateState::Planned, UpdateState::Ready] {
        let mut closed = 0;
        for call in calls {
            for times in 1..=4 {
                let (stage, program) = an_update_in(state);
                for _ in 0..times {
                    stage.live.faults.next(call, LiveFault::Fails);
                }
                closed += closed_after_not_now(&stage, &program);
            }
        }
        assert!(closed > 0, "{state:?}: no door was closed");
    }
}

/// Then a long pause costs nobody anything. A wish that is built meanwhile has an open operation too, and closes no door.
#[test]
fn nobody_waits_while_there_is_no_room_for_a_test() {
    let (stage, program) = an_update_in(UpdateState::Migrated);
    let building = Operation {
        id: operation("a-wish"),
        kind: "build-wish".to_owned(),
        input: serde_json::json!({}),
        steps: vec![],
        state: OperationState::Open,
    };
    run(stage.ledger.add_operation(&building)).unwrap();
    let faults = &stage.fleet.faults;
    faults.next(FleetCall::CopyWorld, FleetFault::Full);
    program.why_not_now();
    assert!(!is_a_door_closed(&stage, &program));
    assert_eq!(run(program.updates.keeps_people_waiting()), Ok(false));
}
