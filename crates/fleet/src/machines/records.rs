use super::{
    operations::{Work, earlier, encode, ledger},
    resources::Created,
};
use yours_core::formats::release::AppSource;
use yours_core::ids::ReleaseId;
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{Made, SoFar, StepError};
use yours_core::serves::World;
use yours_core::version::Base;

impl Work {
    pub async fn register(
        &self,
        so_far: &SoFar,
        machine: &str,
        network: &str,
        world: &World,
        purpose: &Purpose,
    ) -> Result<Made, StepError> {
        let made: Created = earlier(so_far, machine)?;
        // A committed row may already have been retired before recovery finishes the journal.
        if let Some(row) = self
            .outside
            .ledger
            .machine(&made.machine)
            .await
            .map_err(ledger)?
        {
            return encode(&row);
        }
        let row = MachineRecord {
            id: made.machine,
            disk: made.disk,
            network: earlier(so_far, network)?,
            world: world.clone(),
            purpose: purpose.clone(),
            state: MachineState::Running,
            operation: so_far.tag.operation.clone(),
            last_used: self.outside.clock.now(),
        };
        self.outside
            .ledger
            .save_machine(&row)
            .await
            .map_err(ledger)?;
        encode(&row)
    }

    pub async fn save_base(
        &self,
        so_far: &SoFar,
        release: &ReleaseId,
        app: &AppSource,
        point: &str,
    ) -> Result<Made, StepError> {
        let base = Base {
            release: release.clone(),
            app: app.clone(),
            point: earlier(so_far, point)?,
        };
        self.outside.ledger.save_base(&base).await.map_err(ledger)?;
        encode(&base.point)
    }
}
