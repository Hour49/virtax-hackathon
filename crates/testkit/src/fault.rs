//! Failures on request: the next call of a kind goes wrong in the way that a test asks for.

use crate::lock;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

/// The planned failures of one fake, for each kind of call, in order.
pub struct Faults<Call, Fault>(Mutex<BTreeMap<Call, VecDeque<Option<Fault>>>>);

impl<Call, Fault> Default for Faults<Call, Fault> {
    fn default() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }
}

impl<Call: Ord, Fault> Faults<Call, Fault> {
    /// The next call of this kind that has no failure planned yet fails like this.
    pub fn next(&self, call: Call, fault: Fault) {
        lock(&self.0)
            .entry(call)
            .or_default()
            .push_back(Some(fault));
    }

    /// The next call of this kind that has nothing planned yet goes well. So a later one can fail.
    pub fn goes_well(&self, call: Call) {
        lock(&self.0).entry(call).or_default().push_back(None);
    }

    /// How many planned failures did not happen. A test that expects them all checks for 0.
    pub fn left(&self) -> usize {
        lock(&self.0).values().flatten().flatten().count()
    }

    /// Whatever is still planned does not happen. For a program that ended before it came to that call.
    pub fn forget(&self) {
        lock(&self.0).clear();
    }

    pub(crate) fn take(&self, call: &Call) -> Option<Fault> {
        lock(&self.0).get_mut(call)?.pop_front().flatten()
    }
}
