//! The page requests that are running now. In memory only: after a restart no old pass works.

use crate::Error;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use yours_core::access::Refusal;
use yours_core::formats::pass::Pass;
use yours_core::ids::RequestId;
use yours_core::serves::World;
use yours_core::time::Time;

/// What the router knows about a page request. It never comes from a machine.
#[derive(Clone)]
pub struct ActivePage {
    pub pass: Pass,
    /// The world of the lease.
    pub world: World,
    /// A page that is only opened may not save.
    pub may_write: bool,
}

/// How a page request ended. Each of them ends the pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageEnd {
    Finished,
    Failed,
    Cancelled,
}

pub(crate) struct Pages(Mutex<BTreeMap<RequestId, ActivePage>>);

impl Pages {
    pub(crate) fn new(pages: Vec<ActivePage>) -> Self {
        let by_request = pages
            .into_iter()
            .map(|page| (page.pass.request.clone(), page));
        Self(Mutex::new(by_request.collect()))
    }

    /// A request ID that is already open keeps its page. Pages whose pass has run out are removed
    /// first, so that a page whose end was never reported does not stay forever.
    pub(crate) fn open(&self, page: ActivePage, now: Time) -> Result<(), Error> {
        let mut pages = self.lock();
        pages.retain(|_, page| page.pass.is_valid_at(now));
        if pages.contains_key(&page.pass.request) {
            return Err(Refusal::PassInvalid.into());
        }
        pages.insert(page.pass.request.clone(), page);
        Ok(())
    }

    /// Ending a page twice does no harm.
    pub(crate) fn end(&self, request: &RequestId) {
        self.lock().remove(request);
    }

    pub(crate) fn get(&self, request: &RequestId) -> Option<ActivePage> {
        self.lock().get(request).cloned()
    }

    /// Every change is a single call on the map, so a panic elsewhere cannot leave it half done.
    fn lock(&self) -> MutexGuard<'_, BTreeMap<RequestId, ActivePage>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
