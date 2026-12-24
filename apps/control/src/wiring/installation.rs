//! The mark on everything that we make on virtax belongs to one ledger.
//!
//! What has our mark and is not in our ledger gets removed (spec 01, "After a crash"). Two programs with
//! the same settings and a ledger each would remove each other's machines. So the ledger has a random
//! name of its own, and the mark ends with it. A copy of the file has the same name: never use both.

use serde_json::Value;
use yours_core::ids::OperationId;
use yours_core::operation::{Operation, OperationState};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::system::Ids;

/// It is written down as an operation that is done: the first thing that ever happened here.
const ID: &str = "installation";
const KIND: &str = "control/installation";

/// `settings` is the name in the profile, for people who look at a list of machines.
pub async fn mark(
    settings: &str,
    ledger: &dyn Ledger,
    ids: &dyn Ids,
) -> Result<String, LedgerError> {
    let damaged = |why: &str| LedgerError::Damaged {
        why: format!("the operation {ID}: {why}"),
    };
    let id = OperationId::new(ID).map_err(|error| damaged(&error.to_string()))?;
    if ledger.operation(&id).await?.is_none() {
        let new = Operation {
            id: id.clone(),
            kind: KIND.to_owned(),
            input: Value::String(OperationId::random(ids).to_string()),
            steps: vec![],
            state: OperationState::Done,
        };
        match ledger.add_operation(&new).await {
            // Another start was faster. Its name counts.
            Ok(()) | Err(LedgerError::AlreadyThere) => {}
            Err(error) => return Err(error),
        }
    }
    let known = ledger.operation(&id).await?.ok_or(LedgerError::Missing)?;
    let name = known.input.as_str().filter(|_| known.kind == KIND);
    let name = name.ok_or_else(|| damaged("it has no name"))?;
    Ok(format!("{settings}.{name}"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use yours_core::ports::ledger::OperationLog;
    use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
    use yours_testkit::system::FakeIds;

    #[tokio::test]
    async fn a_ledger_keeps_its_mark_and_another_one_has_another() {
        let (ids, one, other) = (
            FakeIds::default(),
            FakeLedger::default(),
            FakeLedger::default(),
        );
        let first = mark("yours-live", &one, &ids).await.unwrap();
        assert!(first.starts_with("yours-live."), "{first}");
        assert_eq!(mark("yours-live", &one, &ids).await.unwrap(), first);
        assert_ne!(mark("yours-live", &other, &ids).await.unwrap(), first);
        assert_eq!(one.open_operations().await.unwrap(), []);
    }

    /// A mark that is not in the ledger would be another one after the next start.
    #[tokio::test]
    async fn without_the_ledger_there_is_no_mark() {
        for call in [LedgerCall::ReadOperation, LedgerCall::SaveOperation] {
            let ledger = FakeLedger::default();
            ledger.faults.next(call, LedgerFault::Fails);
            assert!(mark("yours", &ledger, &FakeIds::default()).await.is_err());
        }
    }
}
