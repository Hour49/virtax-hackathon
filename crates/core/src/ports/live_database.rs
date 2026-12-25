//! The machine that the live database runs in, for the switch of an update (spec 05, "Switch") and
//! for the copy that an update is tested on.

use crate::Answer;
use crate::ids::{MachineId, PointId};
use crate::operation::StepError;
use crate::ports::platform::{PlatformError, Tag};

/// Its points are made and removed through `Points`.
pub trait LiveDatabase: Send + Sync {
    /// The one that the data service talks to now.
    fn machine(&self) -> Answer<'_, MachineId, PlatformError>;

    /// Nothing in the machine runs any more, until `go_on`. The switch takes its point meanwhile, so that the
    /// disk and the memory in the point are of one moment (spec 05, "Switch"). Whoever asks the database waits.
    /// Done when it stands still.
    fn stand_still(&self) -> Answer<'_, (), PlatformError>;

    /// Done when the machine runs, also if it never stood still. **Every way back calls it before it asks the
    /// database anything,** because the program can end while the machine stands still, and nobody else wakes it.
    fn go_on(&self) -> Answer<'_, (), PlatformError>;

    /// Stops the live database and starts one from this point in its place. Everything that was
    /// changed since then is gone. Done when the data service talks to the new one and nothing can
    /// reach the old one any more. Saving is paused in it, because it was when the point was taken.
    ///
    /// What it creates carries the tag. After `Unknown` or a crash it is called again with the same
    /// tag and point: then it finishes what it had begun. The operation of the tag ends as `Undone`,
    /// and the regular cleanup removes what such an operation made. It has to spare this machine,
    /// with its disk and its network: the ledger has it as the database of the live world.
    fn go_back<'a>(&'a self, point: &'a PointId, tag: &'a Tag) -> Answer<'a, (), StepError>;
}
