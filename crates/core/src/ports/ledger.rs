//! Our own record of machines, versions, updates and planned work. It stays on the server when the
//! live database goes back to an earlier point.

use crate::Answer;
use crate::ids::{BuildHash, MachineId, OperationId, ReleaseId, UpdateId, VersionId};
use crate::machine::{MachineRecord, MachineState};
use crate::operation::{Operation, OperationState, StepState};
use crate::time::Time;
use crate::version::{Approval, Base, UpdateRecord, VersionRecord};

/// Done means stored: a crash right after the answer loses nothing. `Ok(None)` means that we looked
/// and there is none.
pub trait Ledger: OperationLog {
    /// Adds the machine or replaces its row.
    fn save_machine<'a>(&'a self, machine: &'a MachineRecord) -> Answer<'a, (), LedgerError>;
    fn machine<'a>(&'a self, id: &'a MachineId) -> Answer<'a, Option<MachineRecord>, LedgerError>;
    /// All machines, also those that are gone.
    fn machines(&self) -> Answer<'_, Vec<MachineRecord>, LedgerError>;
    /// The machines that are not gone, also those that we know nothing of now (`Unknown`), oldest first.
    /// Rows of gone machines only grow in number, so whoever asks often asks this.
    fn machines_there(&self) -> Answer<'_, Vec<MachineRecord>, LedgerError> {
        Box::pin(async move {
            let mut rows = self.machines().await?;
            rows.retain(|row| row.state != MachineState::Gone);
            Ok(rows)
        })
    }

    /// Adds the base of a release or replaces its row.
    fn save_base<'a>(&'a self, base: &'a Base) -> Answer<'a, (), LedgerError>;
    fn base<'a>(&'a self, release: &'a ReleaseId) -> Answer<'a, Option<Base>, LedgerError>;
    fn bases(&self) -> Answer<'_, Vec<Base>, LedgerError>;
    /// Done when there is no row. Repeating it does no harm.
    fn remove_base<'a>(&'a self, release: &'a ReleaseId) -> Answer<'a, (), LedgerError>;

    /// Adds the version or replaces its row.
    fn save_version<'a>(&'a self, version: &'a VersionRecord) -> Answer<'a, (), LedgerError>;
    fn version<'a>(&'a self, id: &'a VersionId) -> Answer<'a, Option<VersionRecord>, LedgerError>;
    /// All versions, oldest first. A row that is replaced keeps its place.
    fn versions(&self) -> Answer<'_, Vec<VersionRecord>, LedgerError>;

    /// Stores the owner's yes. Who may say it is decided before this call.
    fn approve<'a>(&'a self, approval: &'a Approval) -> Answer<'a, (), LedgerError>;
    fn take_back<'a>(&'a self, build: &'a BuildHash, at: Time) -> Answer<'a, (), LedgerError>;
    /// The latest approval of this build, also when it was taken back.
    fn approval<'a>(&'a self, build: &'a BuildHash) -> Answer<'a, Option<Approval>, LedgerError>;

    /// Adds the update or replaces its row.
    fn save_update<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, (), LedgerError>;
    fn update<'a>(&'a self, id: &'a UpdateId) -> Answer<'a, Option<UpdateRecord>, LedgerError>;
    /// All updates, oldest first. A row that is replaced keeps its place.
    fn updates(&self) -> Answer<'_, Vec<UpdateRecord>, LedgerError>;
}

/// The part of the ledger that the operation runner needs.
pub trait OperationLog: Send + Sync {
    /// Stores a new plan. An ID that is already there is an error.
    fn add_operation<'a>(&'a self, operation: &'a Operation) -> Answer<'a, (), LedgerError>;
    fn set_step<'a>(
        &'a self,
        operation: &'a OperationId,
        step: usize,
        state: &'a StepState,
    ) -> Answer<'a, (), LedgerError>;
    fn set_state<'a>(
        &'a self,
        operation: &'a OperationId,
        state: OperationState,
    ) -> Answer<'a, (), LedgerError>;
    fn operation<'a>(&'a self, id: &'a OperationId) -> Answer<'a, Option<Operation>, LedgerError>;
    /// Every operation that is neither done nor undone, oldest first.
    fn open_operations(&self) -> Answer<'_, Vec<Operation>, LedgerError>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LedgerError {
    #[error("there is no such row")]
    Missing,
    #[error("the row is already there")]
    AlreadyThere,
    #[error("a stored row cannot be read: {why}")]
    Damaged { why: String },
    #[error("the ledger failed: {why}")]
    Failed { why: String },
}
