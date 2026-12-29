//! The ledger in memory. Rows are kept as JSON, as a real store keeps them, so a type that loses
//! something on the way to the disk loses it here too.

use crate::fault::Faults;
use crate::lock;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::{Arc, Mutex};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerCall {
    /// Reading or changing a machine, a base, a version, an approval, a shared wish or an update.
    Read,
    Save,
    /// The part that the operation runner uses.
    ReadOperation,
    SaveOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerFault {
    Fails,
    /// It says that it failed, but the row is stored.
    FailsButDone,
    /// The stored row cannot be read.
    Damaged,
}

/// Rows in the order in which they were added.
#[derive(Default)]
struct Table(Vec<(String, Value)>);

impl Table {
    fn put(&mut self, id: &str, row: &impl Serialize) -> Result<(), LedgerError> {
        let row = serde_json::to_value(row).map_err(|error| failed(&error.to_string()))?;
        match self.0.iter_mut().find(|(key, _)| key == id) {
            Some((_, old)) => *old = row,
            None => self.0.push((id.to_owned(), row)),
        }
        Ok(())
    }

    fn get<T: DeserializeOwned>(&self, id: &str) -> Result<Option<T>, LedgerError> {
        let row = self.0.iter().find(|(key, _)| key == id);
        row.map(|(_, row)| read(row)).transpose()
    }

    fn all<T: DeserializeOwned>(&self) -> Result<Vec<T>, LedgerError> {
        self.0.iter().map(|(_, row)| read(row)).collect()
    }
}

fn read<T: DeserializeOwned>(row: &Value) -> Result<T, LedgerError> {
    T::deserialize(row).map_err(|error| LedgerError::Damaged {
        why: error.to_string(),
    })
}

fn failed(why: &str) -> LedgerError {
    LedgerError::Failed {
        why: why.to_owned(),
    }
}

fn planned(fault: LedgerFault) -> LedgerError {
    match fault {
        LedgerFault::Fails | LedgerFault::FailsButDone => failed("a planned failure"),
        LedgerFault::Damaged => LedgerError::Damaged {
            why: "planned damage".to_owned(),
        },
    }
}

#[derive(Default)]
struct Rows {
    machines: Table,
    bases: Table,
    versions: Table,
    approvals: Table,
    shared_wishes: Table,
    updates: Table,
    operations: Table,
}

/// The fake of `Ledger`.
#[derive(Default)]
pub struct FakeLedger {
    rows: Arc<Mutex<Rows>>,
    pub faults: Faults<LedgerCall, LedgerFault>,
}

impl FakeLedger {
    /// The same rows, as the program finds them after a restart.
    pub fn open_again(&self) -> Self {
        Self {
            rows: Arc::clone(&self.rows),
            faults: Faults::default(),
        }
    }

    /// Another program wrote this operation, so its steps are others.
    pub fn change_plan(
        &self,
        id: &OperationId,
        change: impl FnOnce(&mut Operation),
    ) -> Result<(), LedgerError> {
        self.change_operation(id, |operation| {
            change(operation);
            Ok(())
        })
    }

    fn call<T>(
        &self,
        call: LedgerCall,
        act: impl FnOnce(&mut Rows) -> Result<T, LedgerError>,
    ) -> Result<T, LedgerError> {
        match self.faults.take(&call) {
            None => act(&mut lock(&self.rows)),
            Some(fault) => {
                if fault == LedgerFault::FailsButDone {
                    act(&mut lock(&self.rows))?;
                }
                Err(planned(fault))
            }
        }
    }

    fn change_shared_wish(
        &self,
        family: &FamilyId,
        change: impl FnOnce(&mut SharedWish),
    ) -> Result<(), LedgerError> {
        self.call(LedgerCall::Save, |rows| {
            let found = rows.shared_wishes.get(family.as_str())?;
            let mut wish = found.ok_or(LedgerError::Missing)?;
            change(&mut wish);
            rows.shared_wishes.put(family.as_str(), &wish)
        })
    }

    fn change_operation(
        &self,
        id: &OperationId,
        change: impl FnOnce(&mut Operation) -> Result<(), LedgerError>,
    ) -> Result<(), LedgerError> {
        self.call(LedgerCall::SaveOperation, |rows| {
            let found = rows.operations.get(id.as_str())?;
            let mut operation = found.ok_or(LedgerError::Missing)?;
            change(&mut operation)?;
            rows.operations.put(id.as_str(), &operation)
        })
    }
}

impl Ledger for FakeLedger {
    fn save_machine<'a>(&'a self, machine: &'a MachineRecord) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                rows.machines.put(machine.id.as_str(), machine)
            })
        })
    }

    fn machine<'a>(&'a self, id: &'a MachineId) -> Answer<'a, Option<MachineRecord>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.machines.get(id.as_str())) })
    }

    fn machines(&self) -> Answer<'_, Vec<MachineRecord>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.machines.all()) })
    }

    fn save_base<'a>(&'a self, base: &'a Base) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                rows.bases.put(base.release.as_str(), base)
            })
        })
    }

    fn base<'a>(&'a self, release: &'a ReleaseId) -> Answer<'a, Option<Base>, LedgerError> {
        Box::pin(
            async move { self.call(LedgerCall::Read, |rows| rows.bases.get(release.as_str())) },
        )
    }

    fn bases(&self) -> Answer<'_, Vec<Base>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.bases.all()) })
    }

    fn remove_base<'a>(&'a self, release: &'a ReleaseId) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                rows.bases.0.retain(|(id, _)| id != release.as_str());
                Ok(())
            })
        })
    }

    fn save_version<'a>(&'a self, version: &'a VersionRecord) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                rows.versions.put(version.id.as_str(), version)
            })
        })
    }

    fn replace_version<'a>(
        &'a self,
        was: Option<&'a VersionRecord>,
        now: &'a VersionRecord,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                let id = now.id.as_str();
                if rows.versions.get::<VersionRecord>(id)?.as_ref() != was {
                    return Err(LedgerError::Changed);
                }
                rows.versions.put(id, now)
            })
        })
    }

    fn version<'a>(&'a self, id: &'a VersionId) -> Answer<'a, Option<VersionRecord>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.versions.get(id.as_str())) })
    }

    fn versions(&self) -> Answer<'_, Vec<VersionRecord>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.versions.all()) })
    }

    fn approve<'a>(&'a self, approval: &'a Approval) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                rows.approvals.put(approval.build.0.as_str(), approval)
            })
        })
    }

    fn take_back<'a>(&'a self, build: &'a BuildHash, at: Time) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                let found = rows.approvals.get::<Approval>(build.0.as_str())?;
                let mut approval = found.ok_or(LedgerError::Missing)?;
                approval.taken_back = Some(at);
                rows.approvals.put(build.0.as_str(), &approval)
            })
        })
    }

    fn approval<'a>(&'a self, build: &'a BuildHash) -> Answer<'a, Option<Approval>, LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Read, |rows| {
                rows.approvals.get(build.0.as_str())
            })
        })
    }

    fn set_sharing<'a>(
        &'a self,
        version: &'a VersionId,
        from: Sharing,
        to: Sharing,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                let found = rows.versions.get::<VersionRecord>(version.as_str())?;
                let row = found.ok_or(LedgerError::Missing)?;
                if row.sharing != from && row.sharing != to {
                    return Err(LedgerError::Changed);
                }
                let row = VersionRecord { sharing: to, ..row };
                rows.versions.put(version.as_str(), &row)
            })
        })
    }

    fn add_shared_wish<'a>(&'a self, wish: &'a SharedWish) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                let family = wish.family.as_str();
                if rows.shared_wishes.get::<SharedWish>(family)?.is_some() {
                    return Err(LedgerError::AlreadyThere);
                }
                rows.shared_wishes.put(family, wish)
            })
        })
    }

    fn shared_wish<'a>(
        &'a self,
        family: &'a FamilyId,
    ) -> Answer<'a, Option<SharedWish>, LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Read, |rows| {
                rows.shared_wishes.get(family.as_str())
            })
        })
    }

    fn shared_wishes(&self) -> Answer<'_, Vec<SharedWish>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.shared_wishes.all()) })
    }

    fn set_factory_report<'a>(
        &'a self,
        family: &'a FamilyId,
        report: &'a FactoryReport,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.change_shared_wish(family, |wish| wish.factory = Some(report.clone()))
        })
    }

    fn add_joined<'a>(
        &'a self,
        family: &'a FamilyId,
        person: &'a PersonId,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.change_shared_wish(family, |wish| {
                wish.joined.insert(person.clone());
            })
        })
    }

    fn change_open<'a>(
        &'a self,
        family: &'a FamilyId,
        was: Option<&'a Open>,
        now: &'a Open,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                let found = rows.shared_wishes.get(family.as_str())?;
                let mut wish: SharedWish = found.ok_or(LedgerError::Missing)?;
                if wish.open.as_ref() != was {
                    return Err(LedgerError::Changed);
                }
                wish.open = Some(now.clone());
                rows.shared_wishes.put(family.as_str(), &wish)
            })
        })
    }

    fn save_update<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                rows.updates.put(update.id.as_str(), update)
            })
        })
    }

    fn replace_update<'a>(
        &'a self,
        was: Option<&'a UpdateRecord>,
        now: &'a UpdateRecord,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::Save, |rows| {
                let id = now.id.as_str();
                if rows.updates.get::<UpdateRecord>(id)?.as_ref() != was {
                    return Err(LedgerError::Changed);
                }
                rows.updates.put(id, now)
            })
        })
    }

    fn update<'a>(&'a self, id: &'a UpdateId) -> Answer<'a, Option<UpdateRecord>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.updates.get(id.as_str())) })
    }

    fn updates(&self) -> Answer<'_, Vec<UpdateRecord>, LedgerError> {
        Box::pin(async move { self.call(LedgerCall::Read, |rows| rows.updates.all()) })
    }
}

impl OperationLog for FakeLedger {
    fn add_operation<'a>(&'a self, operation: &'a Operation) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::SaveOperation, |rows| {
                let id = operation.id.as_str();
                if rows.operations.get::<Operation>(id)?.is_some() {
                    return Err(LedgerError::AlreadyThere);
                }
                rows.operations.put(id, operation)
            })
        })
    }

    fn set_step<'a>(
        &'a self,
        operation: &'a OperationId,
        step: usize,
        state: &'a StepState,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.change_operation(operation, |operation| {
                let step = operation.steps.get_mut(step).ok_or(LedgerError::Missing)?;
                step.state = state.clone();
                Ok(())
            })
        })
    }

    fn set_state<'a>(
        &'a self,
        operation: &'a OperationId,
        state: OperationState,
    ) -> Answer<'a, (), LedgerError> {
        Box::pin(async move {
            self.change_operation(operation, |operation| {
                operation.state = state;
                Ok(())
            })
        })
    }

    fn operation<'a>(&'a self, id: &'a OperationId) -> Answer<'a, Option<Operation>, LedgerError> {
        Box::pin(async move {
            self.call(LedgerCall::ReadOperation, |rows| {
                rows.operations.get(id.as_str())
            })
        })
    }

    fn open_operations(&self) -> Answer<'_, Vec<Operation>, LedgerError> {
        Box::pin(async move {
            let all = self.call(LedgerCall::ReadOperation, |rows| {
                rows.operations.all::<Operation>()
            })?;
            let is_open = |operation: &Operation| match operation.state {
                OperationState::Open | OperationState::Undoing => true,
                OperationState::Done | OperationState::Undone => false,
            };
            Ok(all.into_iter().filter(is_open).collect())
        })
    }
}
