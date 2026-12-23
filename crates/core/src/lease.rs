//! The right to use a machine. While a lease is open, the machine is not put to sleep or removed.

use crate::ids::MachineId;
use std::fmt;

/// How a lease ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GivenBack {
    /// The whole answer was sent.
    Finished,
    /// The caller was cancelled or forgot it. The guest may still be working on the request.
    Abandoned,
}

/// Gives itself back when it goes out of scope, so a caller that fails or is cancelled cannot keep
/// a machine awake for ever.
#[must_use = "the machine may go to sleep as soon as the lease is dropped"]
pub struct Lease {
    machine: MachineId,
    give_back: Option<Box<dyn FnOnce(GivenBack) + Send>>,
}

impl Lease {
    /// Made by the fleet only. `give_back` runs exactly once. It must not block or panic.
    pub fn new(machine: MachineId, give_back: impl FnOnce(GivenBack) + Send + 'static) -> Self {
        Self {
            machine,
            give_back: Some(Box::new(give_back)),
        }
    }

    pub fn machine(&self) -> &MachineId {
        &self.machine
    }

    /// Call this after the last byte of the answer.
    pub fn finish(mut self) {
        self.end(GivenBack::Finished);
    }

    fn end(&mut self, how: GivenBack) {
        if let Some(give_back) = self.give_back.take() {
            give_back(how);
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.end(GivenBack::Abandoned);
    }
}

impl fmt::Debug for Lease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Lease({})", self.machine)
    }
}
