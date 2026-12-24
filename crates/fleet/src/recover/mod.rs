//! What is left on virtax after a crash, and what the ledger has that virtax lost (spec 01, "After a
//! crash").
//!
//! `MachineFleet::tidy` ends the operations that the ledger knows. This is the other direction: it lists
//! what has our mark, compares it with the ledger, and removes what is left over. The spec says how a
//! leftover is told from something that is just being made. No clock takes part in that.
//!
//! **When:** `control`'s regular work calls `pass` where it calls `tidy` now: at start, and then every
//! few minutes. Requests need not wait for the first pass.

use crate::machines::{MachineFleet, Unreadable};
use std::sync::Arc;
use yours_core::ids::{DiskId, MachineId, NetworkId, PointId};
use yours_core::ports::live_database::LiveDatabase;

/// Use one for the whole program: it remembers what it could not decide yet.
pub struct Recovery {
    fleet: MachineFleet,
    live: Arc<dyn LiveDatabase>,
    unreadable: Unreadable,
}

/// Something on virtax with our mark.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    Machine(MachineId),
    Disk(DiskId),
    Network(NetworkId),
    Point(PointId),
}

/// What one pass did. An empty one means that all was looked at and all was right.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pass {
    /// It was left over, and is gone.
    pub removed: Vec<Thing>,
    /// The ledger had them, and virtax says that they do not exist. Their rows are `Gone` now, and their
    /// disks and networks are removed.
    pub lost_machines: Vec<MachineId>,
    /// A base, a school or a version names them, and virtax does not have them. Nothing was changed: only
    /// whoever made them can make them again.
    pub lost_points: Vec<PointId>,
    /// Nothing in the ledger names it, and it stays for now. It could belong to the live database, or
    /// somebody could be about to save it. What an open operation made is not in here.
    pub kept: Vec<Thing>,
    /// This was not looked at, or not removed. While something is in here, nobody may say that nothing
    /// is left.
    pub not_done: Vec<NotDone>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotDone {
    pub what: Part,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// `tidy` could not end all operations.
    Operations,
    /// Without the ledger, nothing is removed.
    Ledger,
    /// Which machine it is. Without that, nothing is removed that could be it.
    LiveDatabase,
    Machines,
    Disks,
    Networks,
    Points,
    /// This one thing could not be removed, or did not say how it is.
    One(Thing),
}

impl Recovery {
    pub fn new(fleet: MachineFleet, live: Arc<dyn LiveDatabase>) -> Self {
        Self {
            fleet,
            live,
            unreadable: Unreadable::default(),
        }
    }

    /// First `tidy`, then the comparison. It has no error: what fails is in `not_done`, and the rest
    /// goes on. It holds up no request. Dropping the future is the same as a crash.
    pub async fn pass(&self) -> Pass {
        let mut pass = Pass::default();
        if let Err(error) = self.fleet.tidy().await {
            pass.not_done.push(NotDone {
                what: Part::Operations,
                why: error.to_string(),
            });
        }
        let live = self.live.as_ref();
        self.fleet.compare(live, &self.unreadable, &mut pass).await;
        pass
    }
}
