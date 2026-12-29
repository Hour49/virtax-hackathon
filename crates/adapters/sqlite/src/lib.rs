//! The ledger on SQLite: machines, versions, updates and planned actions.

mod memory;
mod open;
mod table;
#[cfg(test)]
mod tests;
mod thread;

use memory::{Memory, Name};
use open::Mode;
use rusqlite::Connection;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::path::Path;
use std::sync::Arc;
use table::{
    APPROVALS, BASES, MACHINES, OPEN, OPERATIONS, SHARED_WISHES, THERE, Table, UPDATES, VERSIONS,
};
use thread::Thread;
use yours_core::Answer;
use yours_core::ids::{
    BuildHash, FamilyId, MachineId, OperationId, PersonId, ReleaseId, UpdateId, VersionId,
};
use yours_core::machine::MachineRecord;
use yours_core::operation::{Operation, OperationState, StepState};
use yours_core::ports::ledger::{Ledger, LedgerError, OperationLog};
use yours_core::sharing::{FactoryReport, Open, SharedWish};
use yours_core::time::Time;
use yours_core::version::{Approval, Base, Sharing, UpdateRecord, VersionRecord};

/// Errors opening the file, before a ledger port exists. The format is SQLite's user_version.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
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

/// The ledger in one SQLite file. "Done" means that the row is on the disk.
///
/// Only one may live for each file. It remembers rows that it has read (`memory.rs`), and does not see what another one
/// changes in them.
#[derive(Debug)]
pub struct SqliteLedger(Thread, Memory);

fn failed(why: impl ToString) -> LedgerError {
    LedgerError::Failed {
        why: why.to_string(),
    }
}

impl SqliteLedger {
    /// Create a missing file, or validate and open an existing file. One in format 1 is brought to format 2.
    /// Invalid files are rejected without changing them or adding sidecar files.
    pub async fn open(path: &Path) -> Result<Self, OpenError> {
        Self::start(path, Mode::Upgrade, None).await
    }

    /// The same, but a file in format 1 is refused with `OldFormat`, and stays as it is.
    pub async fn open_without_upgrade(path: &Path) -> Result<Self, OpenError> {
        Self::start(path, Mode::OnlyOurs, None).await
    }

    /// For the ledger of a run that is over, in format 1 too. It makes and changes nothing, and each write fails. A
    /// file with an interrupted write beside it is refused, because reading it would undo that.
    pub async fn open_to_read(path: &Path) -> Result<Self, OpenError> {
        Self::start(path, Mode::OnlyRead, None).await
    }

    /// Same storage path and transactions as `open`, with the deterministic test seam.
    pub async fn open_with_probe(
        path: &Path,
        probe: Arc<dyn WriteProbe>,
    ) -> Result<Self, OpenError> {
        Self::start(path, Mode::Upgrade, Some(probe)).await
    }

    async fn start(
        path: &Path,
        mode: Mode,
        probe: Option<Arc<dyn WriteProbe>>,
    ) -> Result<Self, OpenError> {
        let thread = Thread::start(path, mode, probe).await?;
        Ok(Self(thread, Memory::default()))
    }

    /// Every write goes this way, so that no row stays in memory that is another one by now.
    /// It forgets the row `key` and the list of `table`, and nothing else. So `change` changes no other row: that one
    /// would stay in memory as it was, and no test sees it.
    fn write<'a, T: Send + 'static>(
        &'a self,
        table: &'static Table,
        key: String,
        change: impl FnOnce(&Connection) -> Result<T, LedgerError> + Send + 'static,
    ) -> Answer<'a, T, LedgerError> {
        Box::pin(async move {
            let writing = self.1.write(table.name, key);
            let write = self.0.call(move |store| {
                let answer = store.write(change);
                writing.over();
                answer
            });
            write.await
        })
    }

    /// From memory if the thread has read it before and nobody writes it, and otherwise in line with all calls.
    /// `keeps`: is this an answer to remember?
    fn known<'a, T: Clone + Send + 'static>(
        &'a self,
        name: Name,
        keeps: fn(&T) -> bool,
        read: impl FnOnce(&Connection) -> Result<T, LedgerError> + Send + 'static,
    ) -> Answer<'a, T, LedgerError> {
        Box::pin(async move {
            let known = self.1.find(&name).filter(|_| !self.0.is_broken());
            if let Some(answer) = known {
                return Ok(answer);
            }
            let memory = self.1.clone();
            let read = self.0.call(move |store| {
                let answer = read(&store.connection)?;
                if keeps(&answer) {
                    memory.keep(name, answer.clone());
                }
                Ok(answer)
            });
            read.await
        })
    }

    fn known_row<'a, T: Serialize + DeserializeOwned + Clone + Send + 'static>(
        &'a self,
        table: &'static Table,
        key: &str,
    ) -> Answer<'a, Option<T>, LedgerError> {
        let key = key.to_owned();
        let name = (table.name, Some(key.clone()));
        self.known(name, Option::is_some, move |on| table.get(on, &key))
    }

    fn known_list<T: Serialize + DeserializeOwned + Clone + Send + 'static>(
        &self,
        table: &'static Table,
    ) -> Answer<'_, Vec<T>, LedgerError> {
        self.known((table.name, None), |_| true, |on| table.all(on))
    }

    fn save<'a>(
        &'a self,
        table: &'static Table,
        key: &str,
        record: &(impl Serialize + DeserializeOwned),
    ) -> Answer<'a, (), LedgerError> {
        match table.cells(record) {
            Ok(cells) => self.write(table, key.to_owned(), move |on| table.put(on, &cells)),
            Err(error) => Box::pin(async { Err(error) }),
        }
    }

    /// Compares and writes in one transaction, so nobody can change the row in between.
    fn replace<'a, T>(
        &'a self,
        table: &'static Table,
        key: &str,
        was: Option<&T>,
        now: &T,
    ) -> Answer<'a, (), LedgerError>
    where
        T: Serialize + DeserializeOwned + Clone + PartialEq + Send + 'static,
    {
        let (key, was, cells) = (key.to_owned(), was.cloned(), table.cells(now));
        self.write(table, key.clone(), move |on| {
            if table.get::<T>(on, &key)? != was {
                return Err(LedgerError::Changed);
            }
            table.put(on, &cells?)
        })
    }

    fn find<'a, T>(&'a self, table: &'static Table, key: &str) -> Answer<'a, Option<T>, LedgerError>
    where
        T: Serialize + DeserializeOwned + Send + 'static,
    {
        let key = key.to_owned();
        self.0.read(move |on| table.get(on, &key))
    }

    fn all<T>(&self, table: &'static Table) -> Answer<'_, Vec<T>, LedgerError>
    where
        T: Serialize + DeserializeOwned + Send + 'static,
    {
        self.0.read(|on| table.all(on))
    }

    /// As `change_operation`.
    fn change_shared_wish<'a>(
        &'a self,
        family: &FamilyId,
        change: impl FnOnce(&mut SharedWish) -> Result<(), LedgerError> + Send + 'static,
    ) -> Answer<'a, (), LedgerError> {
        let family = family.clone();
        let key = family.as_str().to_owned();
        self.write(&SHARED_WISHES, key, move |on| {
            let found = SHARED_WISHES.get(on, family.as_str())?;
            let mut wish = found.ok_or(LedgerError::Missing)?;
            change(&mut wish)?;
            SHARED_WISHES.put(on, &SHARED_WISHES.cells(&wish)?)
        })
    }

    /// Reads and writes in one transaction, so that two changes at once both count.
    fn change_operation<'a>(
        &'a self,
        id: &OperationId,
        change: impl FnOnce(&mut Operation) -> Result<(), LedgerError> + Send + 'static,
    ) -> Answer<'a, (), LedgerError> {
        let id = id.clone();
        self.write(&OPERATIONS, id.as_str().to_owned(), move |on| {
            let found = OPERATIONS.get(on, id.as_str())?;
            let mut operation = found.ok_or(LedgerError::Missing)?;
            change(&mut operation)?;
            OPERATIONS.put(on, &OPERATIONS.cells(&operation)?)
        })
    }
}

impl Ledger for SqliteLedger {
    fn save_machine<'a>(&'a self, machine: &'a MachineRecord) -> Answer<'a, (), LedgerError> {
        self.save(&MACHINES, machine.id.as_str(), machine)
    }

    fn machine<'a>(&'a self, id: &'a MachineId) -> Answer<'a, Option<MachineRecord>, LedgerError> {
        self.known_row(&MACHINES, id.as_str())
    }

    fn machines(&self) -> Answer<'_, Vec<MachineRecord>, LedgerError> {
        self.all(&MACHINES)
    }

    fn machines_there(&self) -> Answer<'_, Vec<MachineRecord>, LedgerError> {
        self.0.read(|on| MACHINES.list(on, THERE))
    }

    fn save_base<'a>(&'a self, base: &'a Base) -> Answer<'a, (), LedgerError> {
        self.save(&BASES, base.release.as_str(), base)
    }

    fn base<'a>(&'a self, release: &'a ReleaseId) -> Answer<'a, Option<Base>, LedgerError> {
        self.find(&BASES, release.as_str())
    }

    fn bases(&self) -> Answer<'_, Vec<Base>, LedgerError> {
        self.all(&BASES)
    }

    fn remove_base<'a>(&'a self, release: &'a ReleaseId) -> Answer<'a, (), LedgerError> {
        let release = release.clone();
        self.write(&BASES, release.as_str().to_owned(), move |on| {
            let sql = "DELETE FROM bases WHERE release = ?";
            on.execute(sql, [release.as_str()]).map_err(failed)?;
            Ok(())
        })
    }

    fn save_version<'a>(&'a self, version: &'a VersionRecord) -> Answer<'a, (), LedgerError> {
        self.save(&VERSIONS, version.id.as_str(), version)
    }

    fn replace_version<'a>(
        &'a self,
        was: Option<&'a VersionRecord>,
        now: &'a VersionRecord,
    ) -> Answer<'a, (), LedgerError> {
        self.replace(&VERSIONS, now.id.as_str(), was, now)
    }

    fn version<'a>(&'a self, id: &'a VersionId) -> Answer<'a, Option<VersionRecord>, LedgerError> {
        self.known_row(&VERSIONS, id.as_str())
    }

    fn versions(&self) -> Answer<'_, Vec<VersionRecord>, LedgerError> {
        self.known_list(&VERSIONS)
    }

    fn approve<'a>(&'a self, approval: &'a Approval) -> Answer<'a, (), LedgerError> {
        self.save(&APPROVALS, approval.build.0.as_str(), approval)
    }

    fn take_back<'a>(&'a self, build: &'a BuildHash, at: Time) -> Answer<'a, (), LedgerError> {
        let build = build.clone();
        self.write(&APPROVALS, build.0.as_str().to_owned(), move |on| {
            let found = APPROVALS.get::<Approval>(on, build.0.as_str())?;
            let mut approval = found.ok_or(LedgerError::Missing)?;
            approval.taken_back = Some(at);
            APPROVALS.put(on, &APPROVALS.cells(&approval)?)
        })
    }

    fn approval<'a>(&'a self, build: &'a BuildHash) -> Answer<'a, Option<Approval>, LedgerError> {
        self.known_row(&APPROVALS, build.0.as_str())
    }

    fn set_sharing<'a>(
        &'a self,
        version: &'a VersionId,
        from: Sharing,
        to: Sharing,
    ) -> Answer<'a, (), LedgerError> {
        let version = version.clone();
        self.write(&VERSIONS, version.as_str().to_owned(), move |on| {
            let found = VERSIONS.get::<VersionRecord>(on, version.as_str())?;
            let row = found.ok_or(LedgerError::Missing)?;
            if row.sharing != from && row.sharing != to {
                return Err(LedgerError::Changed);
            }
            let row = VersionRecord { sharing: to, ..row };
            VERSIONS.put(on, &VERSIONS.cells(&row)?)
        })
    }

    fn add_shared_wish<'a>(&'a self, wish: &'a SharedWish) -> Answer<'a, (), LedgerError> {
        let cells = SHARED_WISHES.cells(wish);
        let key = wish.family.as_str().to_owned();
        self.write(&SHARED_WISHES, key, move |on| {
            if SHARED_WISHES.insert(on, &cells?)? {
                Ok(())
            } else {
                Err(LedgerError::AlreadyThere)
            }
        })
    }

    fn shared_wish<'a>(
        &'a self,
        family: &'a FamilyId,
    ) -> Answer<'a, Option<SharedWish>, LedgerError> {
        self.find(&SHARED_WISHES, family.as_str())
    }

    fn shared_wishes(&self) -> Answer<'_, Vec<SharedWish>, LedgerError> {
        self.all(&SHARED_WISHES)
    }

    fn set_factory_report<'a>(
        &'a self,
        family: &'a FamilyId,
        report: &'a FactoryReport,
    ) -> Answer<'a, (), LedgerError> {
        let report = report.clone();
        self.change_shared_wish(family, move |wish| {
            wish.factory = Some(report);
            Ok(())
        })
    }

    fn add_joined<'a>(
        &'a self,
        family: &'a FamilyId,
        person: &'a PersonId,
    ) -> Answer<'a, (), LedgerError> {
        let person = person.clone();
        self.change_shared_wish(family, move |wish| {
            wish.joined.insert(person);
            Ok(())
        })
    }

    fn change_open<'a>(
        &'a self,
        family: &'a FamilyId,
        was: Option<&'a Open>,
        now: &'a Open,
    ) -> Answer<'a, (), LedgerError> {
        let (was, now) = (was.cloned(), now.clone());
        self.change_shared_wish(family, move |wish| {
            if wish.open != was {
                return Err(LedgerError::Changed);
            }
            wish.open = Some(now);
            Ok(())
        })
    }

    fn save_update<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, (), LedgerError> {
        self.save(&UPDATES, update.id.as_str(), update)
    }

    fn replace_update<'a>(
        &'a self,
        was: Option<&'a UpdateRecord>,
        now: &'a UpdateRecord,
    ) -> Answer<'a, (), LedgerError> {
        self.replace(&UPDATES, now.id.as_str(), was, now)
    }

    fn update<'a>(&'a self, id: &'a UpdateId) -> Answer<'a, Option<UpdateRecord>, LedgerError> {
        self.find(&UPDATES, id.as_str())
    }

    fn updates(&self) -> Answer<'_, Vec<UpdateRecord>, LedgerError> {
        self.known_list(&UPDATES)
    }
}

impl OperationLog for SqliteLedger {
    fn add_operation<'a>(&'a self, operation: &'a Operation) -> Answer<'a, (), LedgerError> {
        let cells = OPERATIONS.cells(operation);
        self.write(&OPERATIONS, operation.id.as_str().to_owned(), move |on| {
            if OPERATIONS.insert(on, &cells?)? {
                Ok(())
            } else {
                Err(LedgerError::AlreadyThere)
            }
        })
    }

    fn set_step<'a>(
        &'a self,
        operation: &'a OperationId,
        step: usize,
        state: &'a StepState,
    ) -> Answer<'a, (), LedgerError> {
        let state = state.clone();
        self.change_operation(operation, move |operation| {
            let step = operation.steps.get_mut(step).ok_or(LedgerError::Missing)?;
            step.state = state;
            Ok(())
        })
    }

    fn set_state<'a>(
        &'a self,
        operation: &'a OperationId,
        state: OperationState,
    ) -> Answer<'a, (), LedgerError> {
        self.change_operation(operation, move |operation| {
            operation.state = state;
            Ok(())
        })
    }

    fn operation<'a>(&'a self, id: &'a OperationId) -> Answer<'a, Option<Operation>, LedgerError> {
        self.find(&OPERATIONS, id.as_str())
    }

    fn open_operations(&self) -> Answer<'_, Vec<Operation>, LedgerError> {
        self.0.read(|on| OPERATIONS.list(on, OPEN))
    }
}
