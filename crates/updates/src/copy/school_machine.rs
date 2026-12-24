//! The real `SchoolMaker`: a new machine with an empty database, and the invented school in it.

use super::{SchoolMaker, remove_made_by};
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, ReleaseId};
use yours_core::operation::StepError;
use yours_core::ports::platform::{Disks, Machines, Networks, Size, Tag};

/// Fills the empty database in a machine.
pub trait SchoolFiller: Send + Sync {
    /// A machine runs before the database in it does, so this waits until the database answers, but
    /// not for ever. When it is done, the tables of this release and the invented school are in it,
    /// and no connection to it is open. A database that is not empty is refused.
    fn fill<'a>(
        &'a self,
        machine: &'a MachineId,
        release: &'a ReleaseId,
    ) -> Answer<'a, (), StepError>;
}

/// What a school is made with.
#[derive(Clone)]
pub struct SchoolParts {
    pub machines: Arc<dyn Machines>,
    pub networks: Arc<dyn Networks>,
    pub disks: Arc<dyn Disks>,
    pub filler: Arc<dyn SchoolFiller>,
    /// The same Postgres as the one of the live database, with nothing in it.
    pub image: ImageRef,
    pub size: Size,
}

pub struct SchoolMachine {
    parts: SchoolParts,
}

impl SchoolMachine {
    pub fn new(parts: SchoolParts) -> Self {
        Self { parts }
    }
}

impl SchoolMaker for SchoolMachine {
    fn make<'a>(
        &'a self,
        release: &'a ReleaseId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, StepError> {
        Box::pin(async move {
            let parts = &self.parts;
            let network = parts.networks.create(tag).await?;
            let created = parts
                .machines
                .create(&parts.image, parts.size, &network, tag);
            let machine = created.await?;
            parts.machines.arrived(&machine).await?;
            parts.filler.fill(&machine, release).await?;
            Ok(machine)
        })
    }

    fn remove<'a>(&'a self, tag: &'a Tag) -> Answer<'a, (), StepError> {
        let parts = &self.parts;
        Box::pin(remove_made_by(
            tag,
            &*parts.machines,
            &*parts.disks,
            &*parts.networks,
        ))
    }
}
