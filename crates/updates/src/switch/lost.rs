//! Whether a switch goes back only because the live database could not be reached.

use std::sync::{Mutex, PoisonError};
use yours_core::ids::OperationId;

/// The last switch of this program that could not reach the database. It outlives the switch: if the way back
/// fails as well, `recover` ends it, and still knows why. After a restart nobody knows, and then it counts
/// as a crash.
#[derive(Default)]
pub(super) struct Lost(Mutex<Option<OperationId>>);

impl Lost {
    pub fn note(&self, switch: &OperationId) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(switch.clone());
    }

    pub fn is(&self, switch: &OperationId) -> bool {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            == Some(switch)
    }
}
