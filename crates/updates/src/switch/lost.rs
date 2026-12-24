//! Whether a switch goes back only because the live database could not be reached, and what it said.

use std::sync::{Mutex, PoisonError};
use yours_core::ids::OperationId;

/// The last switch of this program that could not reach the database. It outlives the switch: if the way back
/// fails as well, `recover` ends it, and still knows why. After a restart nobody knows, and then it counts
/// as a crash.
#[derive(Default)]
pub(super) struct Lost(Mutex<Option<(OperationId, String)>>);

impl Lost {
    pub fn note(&self, switch: &OperationId, why: impl ToString) {
        let last = (switch.clone(), why.to_string());
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(last);
    }

    /// `None`: this switch was not lost.
    pub fn why(&self, switch: &OperationId) -> Option<String> {
        let last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (lost, why) = last.as_ref()?;
        (lost == switch).then(|| why.clone())
    }
}
