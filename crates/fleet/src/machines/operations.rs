use super::{
    Outside, Settings,
    activity::Leases,
    build::NewBase,
    coordinator::Coordinator,
    locks::{Held, Names},
    room::Reservation,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use yours_core::formats::{change::FilePath, release::ImageRef};
use yours_core::ids::{MachineId, OperationId, PointId, ReleaseId, VersionId};
use yours_core::machine::Purpose;
use yours_core::operation::{Made, NewOperation, Outcome, RunError, SoFar, Step, StepError};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::platform::PlatformError;
use yours_core::serves::World;

/// All operations of the fleet begin with this.
pub(super) const KIND: &str = "fleet/";
pub(super) const REMOVAL: &str = "fleet/remove";
pub(super) const COPY_WORLD: &str = "fleet/world";
pub(super) const PUBLISH: &str = "fleet/publish";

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
        memory_bytes: u64,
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
        new: NewBase,
        point: String,
    },
    Clean,
    Delete {
        machines: Vec<MachineId>,
        points: Vec<PointId>,
        release: Option<ReleaseId>,
        version: Option<VersionId>,
        retirement: Retirement,
    },
}

pub(super) type Plan = Vec<(String, Action)>;

/// What the ledger keeps of an operation.
#[derive(Serialize, Deserialize)]
pub(super) struct Input {
    /// Under which it runs. They also say what a test world was made for.
    pub names: Names,
    pub plan: Plan,
}

pub(super) struct Work {
    pub name: String,
    pub action: Action,
    pub outside: Outside,
    pub settings: Settings,
    pub leases: Arc<Leases>,
    pub room: Option<Arc<Reservation>>,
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

/// `Gone` is never `NotBuilt` here: it can also be the new machine that is gone. Whoever names a point has looked for it
/// before the first step (`point_exists`), so if it is the point, the next call says so.
pub(super) fn step_error(error: StepError) -> FleetError {
    match error {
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
    pub fn steps(&self, plan: Plan, room: Option<Reservation>) -> Vec<Box<dyn Step>> {
        let room = room.map(Arc::new);
        plan.into_iter()
            .map(|(name, action)| {
                Box::new(Work {
                    name,
                    action,
                    outside: self.outside.clone(),
                    settings: self.settings,
                    leases: self.leases.clone(),
                    room: room.clone(),
                }) as Box<dyn Step>
            })
            .collect()
    }

    pub async fn perform(
        &self,
        held: &Held,
        kind: &str,
        plan: Plan,
        room: Option<Reservation>,
    ) -> Result<BTreeMap<String, Made>, FleetError> {
        match self.begin(held, kind, plan, room).await?.1 {
            Outcome::Done(made) => Ok(made),
            Outcome::StillOpen { why, .. } => Err(step_error(why)),
            Outcome::Undone { why } => Err(why.map_or_else(taken_back, step_error)),
        }
    }

    /// Runs a new operation under these names.
    pub async fn begin(
        &self,
        held: &Held,
        kind: &str,
        plan: Plan,
        room: Option<Reservation>,
    ) -> Result<(OperationId, Outcome), FleetError> {
        let names = held.names().clone();
        let input = Input { names, plan };
        let new = NewOperation {
            id: OperationId::random(&*self.outside.ids),
            kind: kind.to_owned(),
            input: encode(&input).map_err(step_error)?,
        };
        let id = new.id.clone();
        self.unfinished.add(&id, kind, &input.names);
        let steps = self.steps(input.plan, room);
        let outcome = self.runner.start(new, &steps).await.map_err(run_error)?;
        self.unfinished.note(&id, &outcome);
        Ok((id, outcome))
    }
}

pub(super) fn taken_back() -> FleetError {
    PlatformError::Unknown {
        why: "operation was taken back".to_owned(),
    }
    .into()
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
