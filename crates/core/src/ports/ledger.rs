//! Our own record of machines, versions, updates and planned work. It stays on the server when the
//! live database goes back to an earlier point.

use crate::Answer;
use crate::ids::{
    BuildHash, FamilyId, MachineId, OperationId, PersonId, ReleaseId, UpdateId, VersionId,
};
use crate::machine::{MachineRecord, MachineState};
use crate::operation::{Operation, OperationState, StepState};
use crate::sharing::{FactoryReport, Open, SharedWish};
use crate::time::Time;
use crate::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};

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

    /// ONLY FOR TESTS that set up a row: it replaces whatever is there. The program says with
    /// `replace_version` which row it has read. A test in crates/layers looks for calls.
    fn save_version<'a>(&'a self, version: &'a VersionRecord) -> Answer<'a, (), LedgerError>;
    /// Replaces the row that the caller has read, or adds the version if there was none. `Changed`: the row
    /// is another one by now, and nothing was stored.
    fn replace_version<'a>(
        &'a self,
        was: Option<&'a VersionRecord>,
        now: &'a VersionRecord,
    ) -> Answer<'a, (), LedgerError>;
    fn version<'a>(&'a self, id: &'a VersionId) -> Answer<'a, Option<VersionRecord>, LedgerError>;
    /// All versions, oldest first. A row that is replaced keeps its place.
    fn versions(&self) -> Answer<'_, Vec<VersionRecord>, LedgerError>;

    /// Stores the owner's yes. Who may say it is decided before this call.
    fn approve<'a>(&'a self, approval: &'a Approval) -> Answer<'a, (), LedgerError>;
    fn take_back<'a>(&'a self, build: &'a BuildHash, at: Time) -> Answer<'a, (), LedgerError>;
    /// The latest approval of this build, also when it was taken back.
    fn approval<'a>(&'a self, build: &'a BuildHash) -> Answer<'a, Option<Approval>, LedgerError>;

    /// Changes only this field of the version, and only if it is `from` now. Done when it is `to`, also if it
    /// was before. Anything else is `Changed`, and nothing happens.
    ///
    /// Whoever replaces the whole row at the same moment gets `Changed` from `replace_version`, and this stays.
    fn set_sharing<'a>(
        &'a self,
        version: &'a VersionId,
        from: Sharing,
        to: Sharing,
    ) -> Answer<'a, (), LedgerError>;

    /// A family has only one. If it is there, the answer is `AlreadyThere`, and nothing changes. Each part
    /// that can change later has a call of its own.
    fn add_shared_wish<'a>(&'a self, wish: &'a SharedWish) -> Answer<'a, (), LedgerError>;
    fn shared_wish<'a>(
        &'a self,
        family: &'a FamilyId,
    ) -> Answer<'a, Option<SharedWish>, LedgerError>;
    /// Oldest first.
    fn shared_wishes(&self) -> Answer<'_, Vec<SharedWish>, LedgerError>;
    /// Replaces the last report and nothing else.
    fn set_factory_report<'a>(
        &'a self,
        family: &'a FamilyId,
        report: &'a FactoryReport,
    ) -> Answer<'a, (), LedgerError>;
    /// Done when the person is in `joined`. Everybody else stays in it.
    fn add_joined<'a>(
        &'a self,
        family: &'a FamilyId,
        person: &'a PersonId,
    ) -> Answer<'a, (), LedgerError>;
    /// Changes only `SharedWish::open`, and only if it is `was` now. Anything else is `Changed`, and nothing happens.
    fn change_open<'a>(
        &'a self,
        family: &'a FamilyId,
        was: Option<&'a Open>,
        now: &'a Open,
    ) -> Answer<'a, (), LedgerError>;

    /// ONLY FOR TESTS that set up a row: it replaces whatever is there. The program says with
    /// `replace_update` which row it has read. A test in crates/layers looks for calls.
    fn save_update<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, (), LedgerError>;
    /// Like `replace_version`.
    fn replace_update<'a>(
        &'a self,
        was: Option<&'a UpdateRecord>,
        now: &'a UpdateRecord,
    ) -> Answer<'a, (), LedgerError>;
    fn update<'a>(&'a self, id: &'a UpdateId) -> Answer<'a, Option<UpdateRecord>, LedgerError>;
    /// All updates, oldest first. A row that is replaced keeps its place.
    fn updates(&self) -> Answer<'_, Vec<UpdateRecord>, LedgerError>;
}

/// How often `change_version` tries. Somebody else has to change the same row in between each time.
pub const TRIES: usize = 5;

/// Changes the row of a version that the caller has read. If somebody else has changed it since, it is read
/// again, and `decide` decides again from what is there now. `decide` says `None` when nothing has to change
/// any more. After `TRIES` tries the answer is `Changed`, and nothing of this change is stored.
pub async fn change_version(
    ledger: &dyn Ledger,
    mut was: VersionRecord,
    decide: impl Fn(&VersionRecord) -> Option<VersionRecord> + Send + Sync,
) -> Result<Change, LedgerError> {
    for _ in 0..TRIES {
        let Some(now) = decide(&was) else {
            return Ok(Change::NotNeeded(Box::new(was)));
        };
        match ledger.replace_version(Some(&was), &now).await {
            Ok(()) => return Ok(Change::Stored),
            Err(LedgerError::Changed) => {
                let there = ledger.version(&was.id).await?;
                was = there.ok_or(LedgerError::Missing)?;
            }
            Err(error) => return Err(error),
        }
    }
    Err(LedgerError::Changed)
}

#[derive(Debug, Clone, PartialEq)]
#[must_use = "the row can say something else than the caller wanted to write"]
pub enum Change {
    Stored,
    /// The row that decided it.
    NotNeeded(Box<VersionRecord>),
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
    /// Somebody else changed it first.
    #[error("the row has changed")]
    Changed,
    #[error("a stored row cannot be read: {why}")]
    Damaged { why: String },
    #[error("the ledger failed: {why}")]
    Failed { why: String },
}
