#![allow(clippy::unwrap_used)]

use serde::{Deserialize, Serialize};
use serde_json::json;
use yours_core::formats::release::{AppSource, AssetPath};
use yours_core::ids::{BuildHash, Hash};
use yours_core::machine::{MachineRecord, MachineState};
use yours_core::operation::{Operation, OperationState, PlannedStep, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::version::{Approval, Base, UpdateRecord, UpdateState, VersionRecord, WishState};
use yours_testkit::build::{
    Visitor, at, built, machine, operation, person, point, release, update,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rows {
    pub machine: MachineRecord,
    pub other_machine: MachineRecord,
    pub base: Option<Base>,
    pub other_base: Base,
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
        base: Some(base("base-one", "point-before")),
        other_base: base("base-two", "point-untouched"),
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
            used_before: Default::default(),
            lost_switches: 0,
            later_copies: 0,
            without_the_owner: false,
            why_stopped: None,
            cleared_up: false,
        },
        plan: plan("fork"),
    }
}

pub fn base(release_id: &str, point_id: &str) -> Base {
    Base {
        release: release(release_id),
        app: AppSource::Source {
            path: AssetPath::new("app/main.tar").unwrap(),
            sha256: Hash::of(point_id.as_bytes()),
        },
        point: point(point_id),
        school: point(&format!("{point_id}-school")),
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
    ledger.save_base(&rows.base.unwrap()).await?;
    ledger.save_base(&rows.other_base).await?;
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
        base: ledger.base(&release("base-one")).await?,
        other_base: ledger
            .base(&original.other_base.release)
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
    if let Some(action) = action.strip_prefix("base-") {
        return change_base(ledger, action).await;
    }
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

async fn change_base(ledger: &dyn Ledger, action: &str) -> Result<(), LedgerError> {
    match action {
        "insert" => ledger.save_base(&base("base-three", "point-added")).await,
        "replace" => {
            ledger
                .save_base(&base("base-one", "point-replacement"))
                .await
        }
        "remove" => ledger.remove_base(&release("base-one")).await,
        other => Err(LedgerError::Failed {
            why: format!("unknown base test action: {other}"),
        }),
    }
}
