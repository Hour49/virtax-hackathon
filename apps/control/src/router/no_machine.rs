//! What the log says when somebody sees "The app is starting" in place of a page, or that we can't show it because the
//! database or the ledger can't be read. The page is the same for each reason, and only the log can tell them apart. It
//! gets our own words or a code, and nothing of the request.
//!
//! Everybody can come at once, so each reason gets a line at once, and then at most one in `BETWEEN_LINES`, with the
//! number of those that got none.

use super::ViewError;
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
    /// Nobody knows which version the page is for.
    NoDatabase,
    NoLedger,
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

    /// The two others are no trouble of ours.
    pub fn say_failed(&self, error: &ViewError, now: Time) {
        let why = match error {
            ViewError::Store(_) => Why::NoDatabase,
            ViewError::Ledger(_) => Why::NoLedger,
            ViewError::NoSession | ViewError::NoTrial => return,
        };
        if let Some(unsaid_before) = self.count(why, now) {
            tracing::error!(%error, unsaid_before, "we can't say which version a page is for");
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
