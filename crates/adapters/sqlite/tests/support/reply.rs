use std::sync::atomic::{AtomicBool, Ordering};
use yours_adapter_sqlite::WriteProbe;
use yours_core::ports::ledger::LedgerError;

/// Lose only the first successful commit's reply, never the committed transaction.
#[derive(Default)]
pub struct LoseFirstReply(AtomicBool);

pub fn lost_reply() -> LedgerError {
    LedgerError::Failed {
        why: "test: commit succeeded but its reply was lost".into(),
    }
}

impl WriteProbe for LoseFirstReply {
    fn uncommitted(&self) {}

    fn committed(&self) -> Result<(), LedgerError> {
        if self.0.swap(true, Ordering::SeqCst) {
            Ok(())
        } else {
            Err(lost_reply())
        }
    }
}
