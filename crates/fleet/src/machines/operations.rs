use super::{Outside, Settings, coordinator::Coordinator};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;
use yours_core::formats::{
    change::FilePath,
    release::{AppSource, ImageRef},
};
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId, VersionId};
use yours_core::machine::Purpose;
use yours_core::operation::{
    Made, NewOperation, OperationState, Outcome, Resume, RunError, SoFar, Step, StepError,
};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::platform::PlatformError;
use yours_core::serves::World;

#[derive(Clone, Serialize, Deserialize)]
pub(super) enum Source {
    Image(ImageRef),
    Point(PointId),
}

/// Only an explicit platform failure report permits skipping lease drainage.
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Retirement {
    #[default]
    Wait,
    Failed,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) enum Action {
    Network,
    Disk(PointId),
    Machine {
        source: Source,
        network: String,
        disk: Option<String>,
    },
    Arrive(String),
    Write {
        machine: String,
        files: Vec<(FilePath, Vec<u8>)>,
    },
    Health(String),
    Capture(String),
    Register {
        machine: String,
        network: String,
        world: World,
        purpose: Purpose,
    },
    Base {
        release: ReleaseId,
        app: AppSource,
        point: String,
    },
    Clean,
    Delete {
        machines: Vec<MachineId>,
        point: Option<PointId>,
        release: Option<ReleaseId>,
        version: Option<VersionId>,
        #[serde(default)]
        retirement: Retirement,
    },
}

pub(super) type Plan = Vec<(String, Action)>;

pub(super) struct Work {
    pub name: String,
    pub action: Action,
    pub outside: Outside,
    pub settings: Settings,
    pub leases: std::sync::Arc<super::activity::Leases>,
}

pub(super) fn encode(value: &impl Serialize) -> Result<Value, StepError> {
    serde_json::to_value(value).map_err(|error| StepError::Failed {
        why: error.to_string(),
    })
}

pub(super) fn decode<T: DeserializeOwned>(value: Value) -> Result<T, StepError> {
    serde_json::from_value(value).map_err(|error| StepError::Failed {
        why: error.to_string(),
    })
}

pub(super) fn earlier<T: DeserializeOwned>(so_far: &SoFar, name: &str) -> Result<T, StepError> {
    let value = so_far.made(name).ok_or_else(|| StepError::Failed {
        why: format!("missing operation result: {name}"),
    })?;
    decode(value.clone())
}

pub(super) fn ledger(error: LedgerError) -> StepError {
    // Ledger writes can have succeeded even when their answer is lost.
    StepError::Unknown {
        why: error.to_string(),
    }
}

pub(super) fn step_error(error: StepError) -> FleetError {
    match error {
        StepError::Platform(PlatformError::Gone) => FleetError::NotBuilt,
        StepError::Platform(error) => FleetError::Platform(error),
        StepError::Failed { why } => FleetError::CannotStart { why },
        StepError::Unknown { why } => PlatformError::Unknown { why }.into(),
    }
}

pub(super) fn run_error(error: RunError) -> FleetError {
    match error {
        RunError::Ledger(error) => FleetError::Ledger(error),
        other @ (RunError::Stopped
        | RunError::AlreadyRunning
        | RunError::NotFound
        | RunError::SameName
        | RunError::OtherPlan) => LedgerError::Failed {
            why: other.to_string(),
        }
        .into(),
    }
}

impl Coordinator {
    fn steps(&self, plan: Plan) -> Vec<Box<dyn Step>> {
        plan.into_iter()
            .map(|(name, action)| {
                Box::new(Work {
                    name,
                    action,
                    outside: self.outside.clone(),
                    settings: self.settings,
                    leases: self.leases.clone(),
                }) as Box<dyn Step>
            })
            .collect()
    }

    pub async fn perform(
        &self,
        kind: &str,
        plan: Plan,
    ) -> Result<BTreeMap<String, Made>, FleetError> {
        let input = encode(&plan).map_err(step_error)?;
        let steps = self.steps(plan);
        let new = NewOperation {
            id: OperationId::random(&*self.outside.ids),
            kind: kind.to_owned(),
            input,
        };
        match self.runner.start(new, &steps).await.map_err(run_error)? {
            Outcome::Done(made) => Ok(made),
            Outcome::Undone { why: Some(why) } | Outcome::StillOpen { why, .. } => {
                Err(step_error(why))
            }
            Outcome::Undone { why: None } => Err(PlatformError::Unknown {
                why: "operation was taken back".to_owned(),
            }
            .into()),
        }
    }

    pub async fn resume(&self, id: &OperationId, how: Resume) -> Result<Outcome, RunError> {
        let operation = self
            .outside
            .ledger
            .operation(id)
            .await?
            .ok_or(RunError::NotFound)?;
        if !operation.kind.starts_with("fleet/") {
            return Err(RunError::OtherPlan);
        }
        let plan =
            serde_json::from_value(operation.input).map_err(|error| LedgerError::Damaged {
                why: format!("fleet operation {id}: {error}"),
            })?;
        self.runner.resume(id, &self.steps(plan), how).await
    }

    /// Only undoing creations may remain unresolved while fresh work proceeds. An unfinished
    /// retirement or commit still fences new leases. The caller reports deferred cleanup errors.
    pub async fn recover(&self) -> Result<Option<FleetError>, FleetError> {
        let mut pending = None;
        for operation in self.outside.ledger.open_operations().await? {
            if !operation.kind.starts_with("fleet/") {
                continue;
            }
            let outcome = self
                .resume(&operation.id, Resume::Undo)
                .await
                .map_err(run_error)?;
            if let Outcome::StillOpen { why, .. } = outcome {
                let current = self
                    .outside
                    .ledger
                    .operation(&operation.id)
                    .await?
                    .ok_or(LedgerError::Missing)?;
                let error = step_error(why);
                if current.state != OperationState::Undoing
                    || matches!(current.kind.as_str(), "fleet/remove" | "fleet/retire")
                {
                    return Err(error);
                }
                // A late create still owns its journal; retrying admission uses a fresh ID.
                pending.get_or_insert(error);
            }
        }
        Ok(pending)
    }
}

pub(super) fn result<T: DeserializeOwned>(
    made: &BTreeMap<String, Made>,
    name: &str,
) -> Result<T, FleetError> {
    let value = made.get(name).ok_or_else(|| LedgerError::Damaged {
        why: format!("operation did not record {name}"),
    })?;
    decode(value.clone()).map_err(step_error)
}
