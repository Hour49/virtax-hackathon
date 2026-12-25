//! Only one part of an update may pause saving at a time. The live database has one gate, so whoever
//! is done first would open it for the other one too.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// One for the whole program. After a restart, the open operations in the ledger say who paused.
#[derive(Clone, Default)]
pub struct OnePause(Arc<AtomicBool>);

/// The right to pause, until it is dropped.
#[must_use = "somebody else may pause as soon as this is dropped"]
pub struct Pausing(Arc<AtomicBool>);

impl OnePause {
    /// `None`: somebody else has it.
    pub fn take(&self) -> Option<Pausing> {
        let is_taken = self.0.swap(true, Ordering::AcqRel);
        (!is_taken).then(|| Pausing(Arc::clone(&self.0)))
    }

    /// Somebody pauses now.
    pub fn is_taken(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

impl Drop for Pausing {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
