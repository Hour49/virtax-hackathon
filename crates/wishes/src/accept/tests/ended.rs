//! Why a wish that passed its check has ended, for whoever has only the ledger.

use super::stage::{Stage, ana, steps, tried};
use crate::accept::{Problem, ended};
use crate::owner::ForOwner;
use serde_json::{Value, json};
use yours_core::ids::{Hash, OperationId};
use yours_core::operation::{Operation, OperationState, PlannedStep, StepState};
use yours_core::ports::ledger::OperationLog;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::platform::{PlatformCall, PlatformFault};
use yours_testkit::run;

fn reason(stage: &Stage) -> ForOwner {
    let told = run(stage.program().start(&ana(), &steps()));
    let Err(Problem::Owner { reason, .. }) = &told else {
        panic!("{told:?}")
    };
    let stored = run(ended(&*stage.ledger, &steps())).unwrap();
    assert_eq!(stored, told.clone().map(drop));
    *reason
}

#[test]
fn each_end_for_the_owner_has_its_reason() {
    let stage = Stage::new();
    let fault = FleetFault::CannotStart;
    stage.fleet.faults.next(FleetCall::Publish, fault);
    assert_eq!(reason(&stage), ForOwner::DoesNotStart);

    let stage = Stage::new();
    let fault = PlatformFault::Refused;
    stage.platform.faults.next(PlatformCall::Files, fault);
    assert_eq!(reason(&stage), ForOwner::Refused);
}

#[test]
fn whatever_else_happens_is_no_end_for_the_owner() {
    let stage = Stage::new();
    assert_eq!(run(ended(&*stage.ledger, &steps())), Ok(Ok(())));
    assert_eq!(run(ended(&*tried().ledger, &steps())), Ok(Ok(())));

    stage.update();
    run(stage.program().start(&ana(), &steps())).unwrap_err();
    let changed = Ok(Err(Problem::Changed));
    assert_eq!(run(ended(&*stage.ledger, &steps())), changed);

    let fault = LedgerFault::Fails;
    stage.ledger.faults.next(LedgerCall::ReadOperation, fault);
    let unknown = run(ended(&*stage.ledger, &steps()));
    assert!(matches!(unknown, Err(Problem::Later { .. })), "{unknown:?}");
}

/// The form of a row before there were reasons.
#[test]
fn an_older_row_can_still_be_read() {
    let ledger = FakeLedger::default();
    let why = "the text of an error page";
    let id = Hash::of(format!("try-wish/{}", steps()).as_bytes());
    let step = PlannedStep {
        name: "trial".to_owned(),
        state: StepState::Done(json!({ "Err": { "owner": { "why": why } } })),
    };
    let operation = Operation {
        id: OperationId::new(id.as_str()).unwrap(),
        kind: "try-wish".to_owned(),
        input: Value::Null,
        steps: vec![step],
        state: OperationState::Done,
    };
    run(ledger.add_operation(&operation)).unwrap();
    let expected = Problem::Owner {
        reason: ForOwner::NotStored,
        why: why.to_owned(),
    };
    assert_eq!(run(ended(&ledger, &steps())), Ok(Err(expected)));
}
