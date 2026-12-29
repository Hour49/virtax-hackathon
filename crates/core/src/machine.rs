//! What we know about one machine, and the states it goes through.

use crate::ids::{DiskId, MachineId, NetworkId, OperationId, PointId};
use crate::serves::{Serves, World};
use crate::time::Time;
use serde::{Deserialize, Serialize};

/// What a machine is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    /// It answers pages. Only these may ask for data.
    App(Serves),
    /// The database of its world.
    Database,
    /// A change is being built in it. No person's request ever goes here.
    Workspace { from: PointId },
}

/// The life of a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineState {
    Starting,
    Running,
    /// No lease is open and it is about to sleep. New requests wait.
    Draining,
    Sleeping,
    Waking,
    /// It takes no new requests and will be removed.
    Retiring,
    Gone,
    /// A call got no answer. It gets no requests until we have looked it up.
    Unknown,
}

impl MachineState {
    /// Is this step part of a machine's life? Anything else is a bug in the caller.
    pub fn may_become(self, next: Self) -> bool {
        match self {
            Self::Starting | Self::Waking => {
                matches!(next, Self::Running | Self::Retiring | Self::Unknown)
            }
            Self::Running => matches!(next, Self::Draining | Self::Retiring | Self::Unknown),
            Self::Draining => matches!(next, Self::Sleeping | Self::Retiring | Self::Unknown),
            Self::Sleeping => matches!(next, Self::Waking | Self::Retiring | Self::Unknown),
            Self::Unknown => matches!(
                next,
                Self::Running | Self::Sleeping | Self::Retiring | Self::Gone
            ),
            Self::Retiring => next == Self::Gone,
            Self::Gone => false,
        }
    }
}

/// One row of the ledger's `machines` table. A removed machine stays as `Gone`, so that one that
/// shows up late is recognised.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineRecord {
    pub id: MachineId,
    pub world: World,
    pub purpose: Purpose,
    pub state: MachineState,
    /// The operation that made it.
    pub operation: OperationId,
    pub disk: DiskId,
    pub network: NetworkId,
    pub last_used: Time,
    /// How often it was put to sleep: at least so often as it really slept, and never less. Each sleep takes room
    /// on the disk, and removing it gives all of that back. Zero is left out, so rows from before this field can be
    /// read.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sleeps: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde calls it with a reference
fn is_zero(number: &u32) -> bool {
    *number == 0
}
