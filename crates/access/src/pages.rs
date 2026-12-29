//! The page requests that are running now, and the data requests of each. In memory only: after a
//! restart no old pass works.

use crate::Error;
use crate::watch::{Watch, Watched};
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
    /// We gave up one of its reads. It stays so until the page ends.
    took_too_long: bool,
    /// We refused one of its saves, because there were too many. It stays so until the page ends.
    too_many_saves: bool,
    /// The store refused one of its saves, because a trial doesn't save that. It stays so until the page ends.
    trial_did_not_save: bool,
    /// Only for a visit to a test world.
    watch: Option<Watch>,
}

pub(crate) struct Pages(Mutex<Table>);

struct Table {
    open: BTreeMap<RequestId, Open>,
    /// Running requests that have no open page.
    strangers: usize,
}

impl Table {
    /// The count for this page, or the one for strangers. `None`: the page has ended.
    fn running(&mut self, request: Option<&RequestId>) -> Option<&mut usize> {
        match request {
            Some(request) => self.open.get_mut(request).map(|open| &mut open.running),
            None => Some(&mut self.strangers),
        }
    }
}

impl Pages {
    pub(crate) fn new(pages: Vec<ActivePage>) -> Self {
        let by_request = pages
            .into_iter()
            .map(|page| (page.pass.request.clone(), Open::new(page, None)));
        Self(Mutex::new(Table {
            open: by_request.collect(),
            strangers: 0,
        }))
    }

    /// A request ID that is already open keeps its page. Pages whose pass has run out are removed
    /// first, so that a page whose end was never reported does not stay forever. One with an
    /// uncertain save stays, because `end` still has to say so.
    pub(crate) fn open(
        &self,
        page: ActivePage,
        watch: Option<Watch>,
        now: Time,
    ) -> Result<(), Error> {
        let pages = &mut self.lock().open;
        pages.retain(|_, open| {
            open.page.pass.is_valid_at(now) || open.running > 0 || open.uncertain_saves > 0
        });
        if pages.contains_key(&page.pass.request) {
            return Err(Refusal::PassInvalid.into());
        }
        pages.insert(page.pass.request.clone(), Open::new(page, watch));
        Ok(())
    }

    /// Ending a page twice does no harm: only the first time can say something.
    pub(crate) fn end(&self, request: &RequestId) -> Result<(), SaveUncertain> {
        match self.lock().open.remove(request) {
            Some(open) if open.uncertain_saves > 0 => Err(SaveUncertain),
            Some(_) | None => Ok(()),
        }
    }

    /// Ends a page, and gives its recording away. `None`: there is no such page, or nobody watched it.
    pub(crate) fn end_watched(&self, request: &RequestId) -> Option<Watched> {
        let open = self.lock().open.remove(request)?;
        Some(open.watch?.ended(open.uncertain_saves > 0))
    }

    /// The recording of the open page that has exactly this pass.
    pub(crate) fn watching<T>(
        &self,
        pass: &Pass,
        write: impl FnOnce(&mut Watch) -> T,
    ) -> Option<T> {
        let mut table = self.lock();
        let open = table.open.get_mut(&pass.request)?;
        let watch = open.watch.as_mut().filter(|_| open.page.pass == *pass)?;
        Some(write(watch))
    }

    /// The recording of this page, if it is still open.
    pub(crate) fn watched(&self, request: &RequestId, write: impl FnOnce(&mut Watch)) {
        let mut table = self.lock();
        let open = table.open.get_mut(request);
        if let Some(watch) = open.and_then(|open| open.watch.as_mut()) {
            write(watch);
        }
    }

    /// We gave up a read that came with this pass. Only the open page that has exactly this pass knows it.
    pub(crate) fn read_given_up(&self, pass: &Pass) {
        let mut table = self.lock();
        let open = table.open.get_mut(&pass.request);
        if let Some(open) = open.filter(|open| open.page.pass == *pass) {
            open.took_too_long = true;
            if let Some(watch) = open.watch.as_mut() {
                watch.our_failure(Error::TookTooLong);
            }
        }
    }

    /// We refused a save that came with this pass, which is the pass of an open page.
    pub(crate) fn save_refused(&self, pass: &Pass) {
        if let Some(open) = self.lock().open.get_mut(&pass.request) {
            open.too_many_saves = true;
        }
    }

    pub(crate) fn too_many_saves(&self, request: &RequestId) -> bool {
        let table = self.lock();
        let open = table.open.get(request);
        open.is_some_and(|open| open.too_many_saves)
    }

    /// A trial doesn't save what came with this pass, which is the pass of an open page.
    pub(crate) fn not_in_a_trial(&self, pass: &Pass) {
        if let Some(open) = self.lock().open.get_mut(&pass.request) {
            open.trial_did_not_save = true;
        }
    }

    pub(crate) fn trial_did_not_save(&self, request: &RequestId) -> bool {
        let table = self.lock();
        let open = table.open.get(request);
        open.is_some_and(|open| open.trial_did_not_save)
    }

    pub(crate) fn took_too_long(&self, request: &RequestId) -> bool {
        let table = self.lock();
        table
            .open
            .get(request)
            .is_some_and(|open| open.took_too_long)
    }

    /// A place for one more data request, before it costs anything. One whose pass is the pass of an
    /// open page takes a place of that page. All others can only be refused, and they share `most`
    /// places among everyone.
    pub(crate) fn place(&self, pass: Option<&Pass>, most: usize) -> Result<Place<'_>, Error> {
        let mut table = self.lock();
        let page = pass.filter(|pass| {
            let open = table.open.get(&pass.request);
            open.is_some_and(|open| open.page.pass == **pass)
        });
        let request = page.map(|pass| pass.request.clone());
        let running = table.running(request.as_ref()).ok_or(Refusal::PageEnded)?;
        if *running >= most {
            return Err(Error::TooManyRequests);
        }
        *running += 1;
        Ok(Place {
            pages: self,
            request,
            settles_save: false,
        })
    }

    /// A panic elsewhere cannot leave the map half changed: nothing in here panics.
    fn lock(&self) -> MutexGuard<'_, Table> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn has(&self, request: &RequestId) -> bool {
        self.lock().open.contains_key(request)
    }
}

impl Open {
    fn new(page: ActivePage, watch: Option<Watch>) -> Self {
        Self {
            page,
            running: 0,
            uncertain_saves: 0,
            took_too_long: false,
            too_many_saves: false,
            trial_did_not_save: false,
            watch,
        }
    }
}

/// The place of one data request. Dropping it frees the place, also when the call is cancelled.
pub(crate) struct Place<'a> {
    pages: &'a Pages,
    /// `None`: it has no open page.
    request: Option<RequestId>,
    settles_save: bool,
}

impl Place<'_> {
    pub(crate) fn has_page(&self) -> bool {
        self.request.is_some()
    }

    /// Decides whether the request goes to the store. A save counts as uncertain from here on. Both
    /// are one step: `end` comes before it or after it, never in between.
    ///
    /// `decide` sees the page that the pass `names`, so that it can say what does not fit. Whatever it
    /// says, only a request with a place of its own page goes on.
    pub(crate) fn start<T>(
        &self,
        names: Option<&RequestId>,
        saves: bool,
        decide: impl FnOnce(Option<&ActivePage>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut table = self.pages.lock();
        let named = names.and_then(|request| table.open.get(request));
        let decided = decide(named.map(|open| &open.page))?;
        let request = self.request.as_ref();
        let open = request.and_then(|request| table.open.get_mut(request));
        let open = open.ok_or(Refusal::PageEnded)?;
        open.uncertain_saves += usize::from(saves);
        Ok(decided)
    }

    /// The store said for certain what became of the save.
    pub(crate) fn save_is_certain(mut self) {
        self.settles_save = true;
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let mut table = self.pages.lock();
        // `None`: the page ended before this request.
        if let Some(running) = table.running(self.request.as_ref()) {
            *running = running.saturating_sub(1);
        }
        let request = self.request.as_ref();
        if let Some(open) = request.and_then(|request| table.open.get_mut(request)) {
            let settled = usize::from(self.settles_save);
            open.uncertain_saves = open.uncertain_saves.saturating_sub(settled);
        }
    }
}
