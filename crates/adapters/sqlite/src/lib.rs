//! The ledger on SQLite: machines, versions, updates and planned actions.

use std::path::Path;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::ids::{BuildHash, MachineId, OperationId, ReleaseId, UpdateId, VersionId};
use yours_core::machine::MachineRecord;
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, UpdateRecord, VersionRecord};

/// Errors opening the file, before a ledger port exists. Format 1 uses SQLite user_version.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    #[error("SQLite ledger not built yet")]
    NotBuilt,
    #[error("damaged ledger: {why}")]
    Damaged { why: String },
    #[error("old ledger format {found}; supported: {supported}")]
    OldFormat { found: u32, supported: u32 },
    #[error("newer ledger format {found}; supported: {supported}")]
    NewerFormat { found: u32, supported: u32 },
    #[error("read-only ledger: {why}")]
    ReadOnly { why: String },
    #[error("ledger could not be opened: {why}")]
    Io { why: String },
}

/// Test seam around real mutating port transactions; never invoked for open or reads.
pub trait WriteProbe: Send + Sync {
    /// Stop with the write transaction held, AFTER SQL and dirty-page flushing,
    /// BEFORE commit. The implementation may use SQLite cache_flush for this probe.
    fn uncommitted(&self);

    /// Invoke only AFTER successful SQLite COMMIT, before the port reply. Return this
    /// result to the caller, including an injected error; never undo the stored write.
    fn committed(&self) -> Result<(), LedgerError>;
}

/// Signature only; the acceptance tests precede the implementation.
#[derive(Debug)]
pub struct SqliteLedger(());

impl SqliteLedger {
    /// Create a missing file in format 1, or validate and open an existing file.
    /// Invalid files are rejected without changing them or adding sidecar files.
    pub async fn open(_path: &Path) -> Result<Self, OpenError> {
        Err(OpenError::NotBuilt)
    }

    /// Same storage path and transactions as `open`, with the deterministic test seam.
    pub async fn open_with_probe(
        _path: &Path,
        _probe: Arc<dyn WriteProbe>,
    ) -> Result<Self, OpenError> {
        Err(OpenError::NotBuilt)
    }
}

fn unbuilt<'a, T: Send + 'a>() -> Answer<'a, T, LedgerError> {
    Box::pin(async {
        Err(LedgerError::Failed {
            why: "SQLite ledger not built yet".into(),
        })
    })
}

impl Ledger for SqliteLedger {
    fn save_machine<'a>(&'a self, _: &'a MachineRecord) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn machine<'a>(&'a self, _: &'a MachineId) -> Answer<'a, Option<MachineRecord>, LedgerError> {
        unbuilt()
    }
    fn machines(&self) -> Answer<'_, Vec<MachineRecord>, LedgerError> {
        unbuilt()
    }
    fn save_base<'a>(&'a self, _: &'a Base) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn base<'a>(&'a self, _: &'a ReleaseId) -> Answer<'a, Option<Base>, LedgerError> {
        unbuilt()
    }
    fn bases(&self) -> Answer<'_, Vec<Base>, LedgerError> {
        unbuilt()
    }
    fn remove_base<'a>(&'a self, _: &'a ReleaseId) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn save_version<'a>(&'a self, _: &'a VersionRecord) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn version<'a>(&'a self, _: &'a VersionId) -> Answer<'a, Option<VersionRecord>, LedgerError> {
        unbuilt()
    }
    fn versions(&self) -> Answer<'_, Vec<VersionRecord>, LedgerError> {
        unbuilt()
    }
    fn approve<'a>(&'a self, _: &'a Approval) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn take_back<'a>(&'a self, _: &'a BuildHash, _: Time) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn approval<'a>(&'a self, _: &'a BuildHash) -> Answer<'a, Option<Approval>, LedgerError> {
        unbuilt()
    }
    fn save_update<'a>(&'a self, _: &'a UpdateRecord) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn update<'a>(&'a self, _: &'a UpdateId) -> Answer<'a, Option<UpdateRecord>, LedgerError> {
        unbuilt()
    }
    fn updates(&self) -> Answer<'_, Vec<UpdateRecord>, LedgerError> {
        unbuilt()
    }
}

impl OperationLog for SqliteLedger {
    fn add_operation<'a>(&'a self, _: &'a Operation) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn set_step<'a>(
        &'a self,
        _: &'a OperationId,
        _: usize,
        _: &'a StepState,
    ) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn set_state<'a>(
        &'a self,
        _: &'a OperationId,
        _: OperationState,
    ) -> Answer<'a, (), LedgerError> {
        unbuilt()
    }
    fn operation<'a>(&'a self, _: &'a OperationId) -> Answer<'a, Option<Operation>, LedgerError> {
        unbuilt()
    }
    fn open_operations(&self) -> Answer<'_, Vec<Operation>, LedgerError> {
        unbuilt()
    }
}
