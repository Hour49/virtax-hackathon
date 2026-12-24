//! Whether a switch goes back only because the live database could not be reached, or because its point took too
//! long.

use std::sync::{Mutex, PoisonError};
use yours_core::ids::OperationId;

/// Neither says anything about the update, so the switch can come again.
#[derive(Debug, Clone)]
pub(super) enum Why {
    /// What the database said.
    NoDatabase(String),
    SlowPoint,
}

/// The last switch of this program that went back for one of these reasons. It outlives the switch: if the way
/// back fails as well, `recover` ends it, and still knows why. After a restart nobody knows, and then it counts
/// as a crash.
#[derive(Default)]
pub(super) struct Lost(Mutex<Option<(OperationId, Why)>>);

impl Lost {
    pub fn note(&self, switch: &OperationId, why: Why) {
        let last = (switch.clone(), why);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(last);
    }

    /// `None`: this switch has neither reason.
    pub fn why(&self, switch: &OperationId) -> Option<Why> {
        let last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (lost, why) = last.as_ref()?;
        (lost == switch).then(|| why.clone())
    }
}
