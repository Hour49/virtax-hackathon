//! The data of an app package (spec 10). It is the same database as the one of `LiveStore`: the same gate, the same row
//! for each person, the same small records and the same record of repeated saves. `LiveStore::role` and `Names` know
//! the people of the package.

use super::live::{DataError, Saved, StoreError};
use crate::Answer;
use crate::access::Arrived;
use crate::app::{AppRead, AppWrite};
use crate::formats::release::ContractName;
use crate::ids::{Hash, SaveStep};
use crate::serves::World;
use crate::time::Time;
use serde_json::Value;

/// A store has the contracts of the app from its start on (`app::Contracts`), and each world has the tables of one of
/// them. `contract` is the one in which a request is asked. On the tables of a later one it is answered in its own
/// names, and with the rights of the later one. On the tables of an older one, and for an operation that isn't in it, it
/// is refused with `OperationNotAllowed`.
///
/// `ReleaseState::migrate` changes the tables to the next contract, which the migration names by its hash.
pub trait AppStore: Send + Sync {
    /// `Contract::hash` of the one that this world's tables have now. With a contract that the store doesn't have, its
    /// requests would fail, or follow rights that nobody has compared with these data.
    fn made_for<'a>(&'a self, world: &'a World) -> Answer<'a, Hash, StoreError>;

    /// As `LiveStore::read`: lines 5 to 7 of the decision, then the rows that this person may see. A row that they
    /// may not see is left out, and nothing says that it is there.
    fn read_app<'a>(
        &'a self,
        from: &'a Arrived,
        contract: &'a ContractName,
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
        contract: &'a ContractName,
        write: &'a AppWrite,
        now: Time,
    ) -> Answer<'a, Saved, DataError>;
}
