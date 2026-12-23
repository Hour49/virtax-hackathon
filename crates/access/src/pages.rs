//! The page requests that are running now, and the data requests of each. In memory only: after a
//! restart no old pass works.

use crate::Error;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use yours_core::access::Refusal;
use yours_core::formats::pass::Pass;
use yours_core::ids::{FormId, RequestId};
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
    /// The form that the browser sent with the request. Without one, nothing can be saved.
    pub form: Option<FormId>,
    /// The time that the app is told in a test world (spec 07). The live world always gets the real
    /// time, and so does the pass.
    pub fixed_time: Option<Time>,
}

/// How a page request ended. Each of them ends the pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageEnd {
    Finished,
    Failed,
    Cancelled,
}

/// The page has ended, but we don't know whether all its saves were done. The app may say anything
/// about them, so the router shows our own page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("we don't know whether a save of this page was done")]
pub struct SaveUncertain;

struct Open {
    page: ActivePage,
    running: usize,
    /// Saves that started and have no certain answer: they still run, were dropped, or the store
    /// did not say.
    uncertain_saves: usize,
}

pub(crate) struct Pages(Mutex<BTreeMap<RequestId, Open>>);

impl Pages {
    pub(crate) fn new(pages: Vec<ActivePage>) -> Self {
        let by_request = pages
            .into_iter()
            .map(|page| (page.pass.request.clone(), Open::new(page)));
        Self(Mutex::new(by_request.collect()))
    }

    /// A request ID that is already open keeps its page. Pages whose pass has run out are removed
    /// first, so that a page whose end was never reported does not stay forever. One with an
    /// uncertain save stays, because `end` still has to say so.
    pub(crate) fn open(&self, page: ActivePage, now: Time) -> Result<(), Error> {
        let mut pages = self.lock();
        pages.retain(|_, open| {
            open.page.pass.is_valid_at(now) || open.running > 0 || open.uncertain_saves > 0
        });
        if pages.contains_key(&page.pass.request) {
            return Err(Refusal::PassInvalid.into());
        }
        pages.insert(page.pass.request.clone(), Open::new(page));
        Ok(())
    }

    /// Ending a page twice does no harm: only the first time can say something.
    pub(crate) fn end(&self, request: &RequestId) -> Result<(), SaveUncertain> {
        match self.lock().remove(request) {
            Some(open) if open.uncertain_saves > 0 => Err(SaveUncertain),
            Some(_) | None => Ok(()),
        }
    }

    /// Decides about a data request and counts it, in one step: `end` comes before it or after it,
    /// never in between.
    pub(crate) fn start<T>(
        &self,
        request: &RequestId,
        saves: bool,
        most: usize,
        decide: impl FnOnce(Option<&ActivePage>) -> Result<T, Error>,
    ) -> Result<(T, Running<'_>), Error> {
        let mut pages = self.lock();
        let open = pages.get_mut(request);
        let decided = decide(open.as_ref().map(|open| &open.page))?;
        let open = open.ok_or(Refusal::PageEnded)?;
        if open.running >= most {
            return Err(Error::TooManyRequests);
        }
        open.running += 1;
        open.uncertain_saves += usize::from(saves);
        let running = Running {
            pages: self,
            request: request.clone(),
            settles_save: false,
        };
        Ok((decided, running))
    }

    /// A panic elsewhere cannot leave the map half changed: nothing in here panics.
    fn lock(&self) -> MutexGuard<'_, BTreeMap<RequestId, Open>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn has(&self, request: &RequestId) -> bool {
        self.lock().contains_key(request)
    }
}

impl Open {
    fn new(page: ActivePage) -> Self {
        Self {
            page,
            running: 0,
            uncertain_saves: 0,
        }
    }
}

/// One running data request. Dropping it frees its place, also when the call is cancelled.
pub(crate) struct Running<'a> {
    pages: &'a Pages,
    request: RequestId,
    settles_save: bool,
}

impl Running<'_> {
    /// The store said for certain what became of the save.
    pub(crate) fn save_is_certain(mut self) {
        self.settles_save = true;
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        // `None`: the page ended before this request.
        if let Some(open) = self.pages.lock().get_mut(&self.request) {
            open.running = open.running.saturating_sub(1);
            let settled = usize::from(self.settles_save);
            open.uncertain_saves = open.uncertain_saves.saturating_sub(settled);
        }
    }
}
