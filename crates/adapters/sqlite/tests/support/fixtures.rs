#![allow(clippy::unwrap_used)]

use serde::{Deserialize, Serialize};
use serde_json::json;
use yours_core::ids::{BuildHash, Hash};
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::{Operation, OperationState, PlannedStep, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::version::{Approval, UpdateRecord, UpdateState, VersionRecord, WishState};
use yours_testkit::build::{Visitor, at, built, machine, operation, person, release, update};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rows {
    pub machine: MachineRecord,
    pub other_machine: MachineRecord,
    pub version: VersionRecord,
    pub approval: Approval,
    pub update: UpdateRecord,
    pub plan: Operation,
}

pub fn plan(id: &str) -> Operation {
    Operation {
        id: operation(id),
        kind: "fork".into(),
        input: json!({"owner": "ana", "words": "școală 'quoted'\n🦀"}),
        steps: ["network", "machine"]
            .map(|name| PlannedStep {
                name: name.into(),
                state: StepState::Waiting,
            })
            .into(),
        state: OperationState::Open,
    }
}

pub fn rows() -> Rows {
    Rows {
        machine: Visitor::new("ana").machine(),
        other_machine: other_machine("machine-untouched"),
        version: built("larger-text"),
        approval: Approval {
            build: BuildHash(Hash::of(b"approved-build")),
            by: person("ana"),
            at: at(10),
            taken_back: None,
        },
        update: UpdateRecord {
            id: update("update"),
            from: release("old"),
            to: release("new"),
            state: UpdateState::Planned,
            switch: Some(operation("switch")),
            versions: Default::default(),
        },
        plan: plan("fork"),
    }
}

pub fn other_machine(id: &str) -> MachineRecord {
    let mut record = Visitor::new("bea").at(at(11)).machine();
    record.id = machine(id);
    record.state = MachineState::Sleeping;
    record
}

pub async fn seed(ledger: &dyn Ledger) -> Result<(), LedgerError> {
    let rows = rows();
    ledger.save_machine(&rows.machine).await?;
    ledger.save_machine(&rows.other_machine).await?;
    ledger.save_version(&rows.version).await?;
    ledger.approve(&rows.approval).await?;
    ledger.save_update(&rows.update).await?;
    ledger.add_operation(&rows.plan).await
}

pub async fn read(ledger: &dyn Ledger) -> Result<Rows, LedgerError> {
    let original = rows();
    Ok(Rows {
        machine: ledger
            .machine(&original.machine.id)
            .await?
            .ok_or(LedgerError::Missing)?,
        other_machine: ledger
            .machine(&original.other_machine.id)
            .await?
            .ok_or(LedgerError::Missing)?,
        version: ledger
            .version(&original.version.id)
            .await?
            .ok_or(LedgerError::Missing)?,
        approval: ledger
            .approval(&original.approval.build)
            .await?
            .ok_or(LedgerError::Missing)?,
        update: ledger
            .update(&original.update.id)
            .await?
            .ok_or(LedgerError::Missing)?,
        plan: ledger
            .operation(&original.plan.id)
            .await?
            .ok_or(LedgerError::Missing)?,
    })
}

pub async fn change(ledger: &dyn Ledger, action: &str) -> Result<(), LedgerError> {
    let mut next = rows();
    match action {
        "machine" => {
            next.machine.state = MachineState::Gone;
            ledger.save_machine(&next.machine).await
        }
        "machine-insert" => ledger.save_machine(&other_machine("machine-added")).await,
        "version" => {
            next.version.state = WishState::Live;
            ledger.save_version(&next.version).await
        }
        "approval" => {
            next.approval.by = person("second-owner");
            next.approval.at = at(20);
            ledger.approve(&next.approval).await
        }
        "withdrawal" => ledger.take_back(&next.approval.build, at(30)).await,
        "update" => {
            next.update.state = UpdateState::Switching;
            ledger.save_update(&next.update).await
        }
        "plan" => ledger.add_operation(&plan("second-fork")).await,
        "step" => {
            ledger
                .set_step(&next.plan.id, 0, &StepState::Done(json!({"id":"net-7"})))
                .await
        }
        "state" => {
            ledger
                .set_state(&next.plan.id, OperationState::Undoing)
                .await
        }
        other => Err(LedgerError::Failed {
            why: format!("unknown test action: {other}"),
        }),
    }
}
