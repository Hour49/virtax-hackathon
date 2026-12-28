//! The data of an app package (spec 10). It is the same database as the one of `LiveStore`: the same gate, the same row
//! for each person, the same small records and the same record of repeated saves. `LiveStore::role` and `Names` know
//! the people of the package.

use super::live::{DataError, Saved, StoreError};
use crate::Answer;
use crate::access::Arrived;
use crate::app::{AppRead, AppWrite};
use crate::ids::{Hash, SaveStep};
use crate::serves::World;
use crate::time::Time;
use serde_json::Value;

/// A store has one contract from its start on. An operation that isn't in it is refused with `OperationNotAllowed`.
pub trait AppStore: Send + Sync {
    /// `Contract::hash` of the one that this world's tables were made for. The store has a contract of its own, and
    /// with another one its requests would fail, or follow rights that nobody has compared with these data.
    fn made_for<'a>(&'a self, world: &'a World) -> Answer<'a, Hash, StoreError>;

    /// As `LiveStore::read`: lines 5 to 7 of the decision, then the rows that this person may see. A row that they
    /// may not see is left out, and nothing says that it is there.
    fn read_app<'a>(
        &'a self,
        from: &'a Arrived,
        read: &'a AppRead,
        now: Time,
    ) -> Answer<'a, Value, DataError>;

    /// As `LiveStore::save`, in one transaction and in the same order: the gate, the person's row, the right, the
    /// record of repeated saves, the rules about the content, the change with its answer. The saves of one world run
    /// one after the other, so nothing that decides about a save can change while it runs.
    fn save_app<'a>(
        &'a self,
        from: &'a Arrived,
        step: SaveStep,
        write: &'a AppWrite,
        now: Time,
    ) -> Answer<'a, Saved, DataError>;
}
