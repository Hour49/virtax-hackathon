//! What the log says when somebody sees "The app is starting" in place of a page. The page is the same for each
//! reason, and only the log can tell them apart. It gets our own words and nothing of the request.
//!
//! Everybody can come at once, so each reason gets a line at once, and then at most one in `BETWEEN_LINES`, with the
//! number of those that got none.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use yours_core::time::Time;

/// In seconds, as for refused data requests.
const BETWEEN_LINES: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Why {
    /// The fleet did not answer in `machine_time`.
    NoAnswerInTime,
    /// The fleet has an answer: the machine is not ready yet, or somebody else works on it.
    StillStarting,
    /// The fleet has no room for one more.
    Full,
}

/// When each reason had its last line, and how many came since then.
#[derive(Default)]
pub(super) struct NoMachine(Mutex<BTreeMap<Why, (Time, u64)>>);

impl NoMachine {
    pub fn say(&self, why: Why, now: Time) {
        if let Some(unsaid_before) = self.count(why, now) {
            tracing::warn!(?why, unsaid_before, "no machine for a page");
        }
    }

    /// `Some`: this one gets a line, and so many before it got none.
    fn count(&self, why: Why, now: Time) -> Option<u64> {
        // Nothing panics while it is locked.
        let mut said = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match said.get_mut(&why) {
            // If the clock went back, better one line too many than silence until it is there again.
            Some((last, unsaid)) if *last <= now && now.since(*last) < BETWEEN_LINES => {
                *unsaid = unsaid.saturating_add(1);
                None
            }
            Some(_) | None => {
                let before = said.insert(why, (now, 0));
                Some(before.map_or(0, |(_, unsaid)| unsaid))
            }
        }
    }
}
