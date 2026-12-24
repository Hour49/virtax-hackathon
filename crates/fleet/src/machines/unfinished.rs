//! Operations that began and did not end: after a crash, or because a call got no answer.
//!
//! Such an operation still has the names that it was working under, on paper. Whoever needs one of
//! them ends the operation first. Nobody else has to care about it.
//!
//! A removal of machines whose machines are gone, and only a disk or a network is **left**, holds up
//! nobody any more. The regular work tries it again, and so does a retirement that needs its names.

use super::coordinator::{Coordinator, lock};
use super::locks::{Held, Names};
use super::operations::{Action, Input, KIND, REMOVAL, run_error, step_error};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use tokio::sync::OnceCell;
use yours_core::ids::OperationId;
use yours_core::machine::MachineState;
use yours_core::operation::{Operation, OperationState, Outcome, Resume, RunError, StepError};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::LedgerError;

#[derive(Clone)]
struct Open {
    names: Names,
    removes: bool,
    /// Found out when it could not end. After a restart, somebody has to find it out again.
    is_left: bool,
}

/// Which unfinished operations have to end first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Whom {
    InTheWay,
    All,
}

/// Also what is running just now. Then somebody holds its names.
#[derive(Default)]
pub(super) struct Unfinished {
    is_loaded: OnceCell<()>,
    operations: Mutex<BTreeMap<OperationId, Open>>,
}

impl Unfinished {
    pub fn add(&self, id: &OperationId, kind: &str, names: &Names) {
        let open = Open {
            names: names.clone(),
            removes: kind == REMOVAL,
            is_left: false,
        };
        lock(&self.operations).insert(id.clone(), open);
    }

    /// While a removal is not finished, nobody gets one of its machines.
    pub fn removes(&self, names: &Names) -> bool {
        let operations = lock(&self.operations);
        let mut all = operations.values();
        all.any(|open| open.removes && !open.is_left && open.names.meet(names))
    }

    /// Does one of them have to end before these names are free?
    pub fn needs(&self, names: &Names) -> bool {
        self.first(names, Whom::InTheWay, &BTreeSet::new())
            .is_some()
    }

    fn first(
        &self,
        names: &Names,
        whom: Whom,
        except: &BTreeSet<OperationId>,
    ) -> Option<OperationId> {
        let operations = lock(&self.operations);
        let mut all = operations.iter();
        let found = all.find(|(id, open)| {
            let counts = !open.is_left || whom == Whom::All;
            counts && !except.contains(id) && open.names.meet(names)
        });
        found.map(|(id, _)| id.clone())
    }

    fn leave(&self, id: &OperationId) {
        if let Some(open) = lock(&self.operations).get_mut(id) {
            open.is_left = true;
        }
    }

    fn names(&self, id: &OperationId) -> Option<Names> {
        lock(&self.operations)
            .get(id)
            .map(|open| open.names.clone())
    }

    fn all(&self) -> Vec<(OperationId, Names)> {
        let operations = lock(&self.operations);
        let all = operations.iter();
        all.map(|(id, open)| (id.clone(), open.names.clone()))
            .collect()
    }

    pub fn note(&self, id: &OperationId, outcome: &Outcome) {
        match outcome {
            Outcome::Done(_) | Outcome::Undone { .. } => self.drop(id),
            Outcome::StillOpen { .. } => {}
        }
    }

    fn drop(&self, id: &OperationId) {
        lock(&self.operations).remove(id);
    }
}

pub(super) fn input(operation: &Operation) -> Result<Input, LedgerError> {
    serde_json::from_value(operation.input.clone()).map_err(|error| LedgerError::Damaged {
        why: format!("fleet operation {}: {error}", operation.id),
    })
}

impl Coordinator {
    /// Everything begins with this. Only the first time after a restart, it reads the ledger.
    pub async fn load(&self) -> Result<(), LedgerError> {
        let load = async || {
            for operation in self.outside.ledger.open_operations().await? {
                if operation.kind.starts_with(KIND) {
                    let names = input(&operation)?.names;
                    self.unfinished.add(&operation.id, &operation.kind, &names);
                }
            }
            Ok(())
        };
        self.unfinished.is_loaded.get_or_try_init(load).await?;
        Ok(())
    }

    /// Takes the names, when no unfinished operation needs them any more. The second answer is the
    /// error of a creation that is being undone and cannot end now. It never goes forward again, and
    /// what it made carries its label, so new work may begin.
    pub async fn enter(&self, names: Names) -> Result<(Held, Option<FleetError>), FleetError> {
        self.enter_after(Whom::InTheWay, names).await
    }

    /// For a retirement, which has to say if anything is left.
    pub async fn enter_after_all(
        &self,
        names: Names,
    ) -> Result<(Held, Option<FleetError>), FleetError> {
        self.enter_after(Whom::All, names).await
    }

    async fn enter_after(
        &self,
        whom: Whom,
        names: Names,
    ) -> Result<(Held, Option<FleetError>), FleetError> {
        self.load().await?;
        let (mut tried, mut late) = (BTreeSet::new(), None);
        loop {
            let held = self.locks.take(names.clone()).await;
            let Some(id) = self.unfinished.first(&names, whom, &tried) else {
                return Ok((held, late));
            };
            // It may need more names than these.
            drop(held);
            if let Some(names) = self.unfinished.names(&id) {
                let held = self.locks.take(names).await;
                let error = self.end(&held, &id).await?;
                late = late.or(error);
            }
            tried.insert(id);
        }
    }

    /// The caller holds the names of this operation.
    async fn end(&self, _held: &Held, id: &OperationId) -> Result<Option<FleetError>, FleetError> {
        let Some(operation) = self.outside.ledger.operation(id).await? else {
            // Its plan was never stored, so it did nothing.
            self.unfinished.drop(id);
            return Ok(None);
        };
        // A removal counts from the moment it is written down, for example after an approval was
        // taken back. What was being made has nobody who waits for it any more.
        let how = match operation.kind.as_str() {
            REMOVAL => Resume::Finish,
            _ => Resume::Undo,
        };
        let outcome = self.go_on(&operation, how).await;
        let Outcome::StillOpen { why, .. } = outcome.map_err(run_error)? else {
            return Ok(None);
        };
        self.still_open(id, why).await
    }

    /// `Ok`: it could not end, and that holds up nobody.
    pub async fn still_open(
        &self,
        id: &OperationId,
        why: StepError,
    ) -> Result<Option<FleetError>, FleetError> {
        let now = self.outside.ledger.operation(id).await?;
        let now = now.ok_or(LedgerError::Missing)?;
        let error = step_error(why);
        if now.kind == REMOVAL {
            if !self.has_removed_all(&now).await? {
                return Err(error);
            }
            self.unfinished.leave(id);
        } else if now.state != OperationState::Undoing {
            return Err(error);
        }
        Ok(Some(error))
    }

    /// Only for a removal of machines. That of a version or a release goes on keeping everybody out
    /// until its point is gone too, or somebody could start a new machine from it.
    async fn has_removed_all(&self, removal: &Operation) -> Result<bool, FleetError> {
        for (_, action) in input(removal)?.plan {
            let Action::Delete {
                machines,
                points,
                release: None,
                version: None,
                ..
            } = action
            else {
                return Ok(false);
            };
            if !points.is_empty() {
                return Ok(false);
            }
            for machine in machines {
                let row = self.outside.ledger.machine(&machine).await?;
                if row.is_some_and(|row| row.state != MachineState::Gone) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    async fn go_on(&self, operation: &Operation, how: Resume) -> Result<Outcome, RunError> {
        let steps = self.steps(input(operation)?.plan, None);
        let outcome = self.runner.resume(&operation.id, &steps, how).await?;
        self.unfinished.note(&operation.id, &outcome);
        Ok(outcome)
    }

    /// For the recovery, which decides how. `Finish` can make a machine without asking for room
    /// first. The platform refuses what does not fit, and then the operation is undone.
    pub async fn resume(&self, id: &OperationId, how: Resume) -> Result<Outcome, RunError> {
        self.load().await?;
        let operation = self.outside.ledger.operation(id).await?;
        let operation = operation.ok_or(RunError::NotFound)?;
        if !operation.kind.starts_with(KIND) {
            return Err(RunError::OtherPlan);
        }
        let _held = self.locks.take(input(&operation)?.names).await;
        self.go_on(&operation, how).await
    }

    /// Ends whatever can be ended without waiting for somebody. Returns the first error.
    pub async fn end_all(&self) -> Option<FleetError> {
        let mut first = None;
        for (id, names) in self.unfinished.all() {
            let Some(held) = self.locks.try_take(names) else {
                continue;
            };
            match self.end(&held, &id).await {
                Ok(error) => first = first.or(error),
                Err(error) => first = first.or(Some(error)),
            }
        }
        first
    }
}
