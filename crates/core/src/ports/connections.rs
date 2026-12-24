//! Which database the data service talks to, in each world (spec 05, "Copy" and "Switch").

use crate::Answer;
use crate::ids::MachineId;
use crate::ports::live::StoreError;
use crate::serves::World;

/// The other side of `LiveStore` and `ReleaseState`: they find the database of a world through this.
///
/// Both calls cut off what is running on an earlier machine of this world. They don't wait for it,
/// and they don't talk to that machine, because it may be gone. A call that is cut off says `Failed`
/// if its commit was not sent yet, and `Unknown` if it was. A call that was still waiting for its
/// turn never reaches the earlier machine.
///
/// After an error, `world` has no database. Call it again.
pub trait Connections: Send + Sync {
    /// From now on, `world` is the database in this machine. First it ends every connection that
    /// this database had in its memory, with what they had begun. Then it opens new ones, to this
    /// machine and no other. Done when none of ours to an earlier machine of this world is left.
    /// Repeating it does no harm.
    ///
    /// A machine that another world has is refused before anything in it is touched.
    fn connect<'a>(
        &'a self,
        world: &'a World,
        machine: &'a MachineId,
    ) -> Answer<'a, (), StoreError>;

    /// `world` has no database from now on: every call about it fails, and none goes to another
    /// world. For a world without one it is a success.
    fn disconnect<'a>(&'a self, world: &'a World) -> Answer<'a, (), StoreError>;
}
