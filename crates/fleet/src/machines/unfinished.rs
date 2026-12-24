//! Operations that began and did not end: after a crash, or because a call got no answer.
//!
//! Such an operation still has the names that it was working under, on paper. Whoever needs one of
//! them ends the operation first. Nobody else has to care about it.

use super::coordinator::{Coordinator, lock};
use super::locks::{Held, Names};
use super::operations::{Input, KIND, REMOVAL, run_error, step_error};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use tokio::sync::OnceCell;
use yours_core::ids::OperationId;
use yours_core::operation::{Operation, OperationState, Outcome, Resume, RunError};
use yours_core::ports::fleet::FleetError;
use yours_core::ports::ledger::LedgerError;

#[derive(Clone)]
struct Open {
    names: Names,
    removes: bool,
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
        };
        lock(&self.operations).insert(id.clone(), open);
    }

    /// While a removal is not finished, nobody gets one of its machines.
    pub fn removes(&self, names: &Names) -> bool {
        let operations = lock(&self.operations);
        let mut all = operations.values();
        all.any(|open| open.removes && open.names.meet(names))
    }

    fn first(&self, names: &Names, except: &BTreeSet<OperationId>) -> Option<OperationId> {
        let operations = lock(&self.operations);
        let mut all = operations.iter();
        let found = all.find(|(id, open)| !except.contains(id) && open.names.meet(names));
        found.map(|(id, _)| id.clone())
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
        self.load().await?;
        let (mut tried, mut late) = (BTreeSet::new(), None);
        loop {
            let held = self.locks.take(names.clone()).await;
            let Some(id) = self.unfinished.first(&names, &tried) else {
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
        let now = self.outside.ledger.operation(id).await?;
        let now = now.ok_or(LedgerError::Missing)?;
        let error = step_error(why);
        if now.kind == REMOVAL || now.state != OperationState::Undoing {
            return Err(error);
        }
        Ok(Some(error))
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
