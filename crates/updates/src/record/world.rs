//! One of the five worlds: what is sent there, and what is written down.

use super::{FORM_ID, Limits, Outside, Planned, styles};
use crate::compare::{NoPage, RecordedStep, Run, RunState, StepKey};
use crate::crawl::{is_moved, redirects_to};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use yours_core::formats::Route;
use yours_core::formats::check::Action;
use yours_core::ids::{FormId, MachineId, PersonId};
use yours_core::ports::guest::{DialError, Method, Page, PageRequest};
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{CheckError, DataOperation, VisitError};
use yours_core::time::Time;
use yours_pages::TooMuch;
use yours_steps::address::destination;
use yours_steps::find;
use yours_steps::form::{self, NotFilled};

/// Which release runs in a world. The new one can call a label something else.
#[derive(Clone, Copy)]
pub(super) enum Side {
    Old,
    New,
}

/// As in the check runner.
const MAX_REDIRECTS: usize = 5;

pub(super) struct Request {
    path: Route,
    /// The body of a form.
    form: Option<String>,
    is_style: bool,
}

impl Request {
    pub fn get(path: Route) -> Self {
        Self {
            path,
            form: None,
            is_style: false,
        }
    }

    fn to_send(&self) -> PageRequest {
        let header = |name: &str, value: &str| vec![(name.to_owned(), value.to_owned())];
        let (method, headers) = match (&self.form, self.is_style) {
            (Some(_), _) => (
                Method::Post,
                header("content-type", "application/x-www-form-urlencoded"),
            ),
            // The router gives no form ID for a part of a page.
            (None, true) => (Method::Get, header("sec-fetch-dest", "style")),
            (None, false) => (Method::Get, vec![]),
        };
        PageRequest {
            method,
            path: self.path.to_string(),
            headers,
            body: self.form.clone().unwrap_or_default().into_bytes(),
        }
    }
}

/// How a request ended, after its redirects.
enum End {
    /// With the form ID that the app was given for it.
    Page(Page, Option<FormId>),
    TooLarge,
    None(NoPage),
}

impl End {
    fn form_id(&self) -> Option<FormId> {
        match self {
            Self::Page(_, form_id) => form_id.clone(),
            Self::TooLarge | Self::None(_) => None,
        }
    }
}

/// The style files of a page.
enum Styles {
    All(BTreeMap<String, Vec<u8>>),
    /// One is too large, or there are too many.
    TooMuch,
    /// This one gave no answer.
    NoAnswer(Route),
    /// The machine is gone, or the time is over.
    Over,
    /// There was no room for one.
    Full,
}

/// What the person has in front of them.
struct Here {
    key: StepKey,
    path: Route,
    /// `None`: there is no page, or nobody can read it.
    page: Option<yours_pages::Page>,
}

pub(super) struct World<'a> {
    outside: &'a Outside,
    limits: &'a Limits,
    begin: Time,
    app: &'a MachineId,
    side: Side,
    steps: BTreeMap<StepKey, RecordedStep>,
    here: Option<Here>,
    /// Of all pages and style files in `steps`.
    bytes: usize,
    /// It gets no request any more.
    is_over: bool,
    /// There was no room for a page.
    is_full: bool,
}

impl<'a> World<'a> {
    pub fn new(
        outside: &'a Outside,
        limits: &'a Limits,
        begin: Time,
        (app, side): (&'a MachineId, Side),
    ) -> Self {
        Self {
            outside,
            limits,
            begin,
            app,
            side,
            steps: BTreeMap::new(),
            here: None,
            bytes: 0,
            is_over: false,
            is_full: false,
        }
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// So many steps are written down.
    pub fn done(&self) -> usize {
        self.steps.len()
    }

    pub fn into_run(self, planned: usize) -> Run {
        let state = match self.steps.len() {
            all if all == planned => RunState::Complete,
            _ if self.is_full => RunState::Full,
            0 => RunState::Missing,
            _ => RunState::CutOff,
        };
        Run {
            state,
            steps: self.steps,
        }
    }

    /// What the step sends from the page in front of the person. `None`: it can't be done here.
    pub fn request(&self, step: &Planned<'_>) -> Result<Option<Request>, CheckError> {
        let action = step.action(self.side);
        if let Action::Open(path) = action {
            return Ok(Some(Request::get(path.clone())));
        }
        let Some((here, page)) = self
            .here
            .as_ref()
            .and_then(|here| Some((here, here.page.as_ref()?)))
        else {
            return Ok(None);
        };
        let (address, form) = match action {
            Action::Open(_) => return Ok(None),
            Action::Follow(link) => match find::address(page, link) {
                Ok(address) => (address, None),
                Err(_) => return Ok(None),
            },
            Action::Submit(submit) => match form::fill(page, submit, &mut Vec::new()) {
                Ok(form) => (form.address, Some(form.body)),
                Err(NotFilled::Failed(_)) => return Ok(None),
                Err(NotFilled::FieldTwice(_)) => {
                    let StepKey { journey, step, .. } = &step.key;
                    let why = format!("journey {journey}, step {step}: it sets one field twice");
                    return Err(CheckError::BadCheck { why });
                }
            },
        };
        let path = destination(&here.path, address).filter(|_| !is_moved(page));
        Ok(path.map(|path| Request {
            path,
            form,
            is_style: false,
        }))
    }

    /// Sends it, and writes down where it ended. `None`: nothing could be written down.
    pub async fn go(
        &mut self,
        key: &StepKey,
        request: Request,
        possible: bool,
    ) -> Result<Option<Route>, StoreError> {
        let mut operations = Vec::new();
        let end = self.send(&key.person, request, &mut operations).await?;
        let Some((mut path, end)) = end else {
            self.is_over = true;
            return Ok(None);
        };
        let mut files = BTreeMap::new();
        let mut read = None;
        let given = end.form_id();
        let page = match end {
            End::None(why) => Err(why),
            // Nobody knows its status.
            End::TooLarge => Ok(too_much(200, vec![])),
            End::Page(page, _) => match yours_pages::read(&page.body) {
                Err(TooMuch) => Ok(page),
                Ok(its) => {
                    let ahead = styles::of_page(&its, &path);
                    let size = page.body.len();
                    let styles = self.styles(&key.person, ahead, size, &mut operations);
                    match styles.await? {
                        Styles::All(all) => {
                            files = all;
                            read = Some(its);
                            Ok(page)
                        }
                        Styles::TooMuch => Ok(too_much(page.status, page.headers)),
                        Styles::NoAnswer(at) => {
                            path = at;
                            Err(NoPage::NoAnswer)
                        }
                        end @ (Styles::Over | Styles::Full) => {
                            self.is_full = matches!(end, Styles::Full);
                            self.is_over = true;
                            return Ok(None);
                        }
                    }
                }
            },
        };
        let is_silent = page == Err(NoPage::NoAnswer);
        let step = RecordedStep {
            possible,
            address: path.to_string(),
            // Only what is written down. The person goes on from the page as it came.
            page: page.map(|page| with_our_word(page, given.as_ref())),
            operations,
            styles: files,
        };
        if !self.keep(key, step) {
            return Ok(None);
        }
        // Nobody knows what it saved, so any later page could differ for that reason alone.
        self.is_over = is_silent;
        self.here = Some(Here {
            key: key.clone(),
            path: path.clone(),
            page: read,
        });
        Ok(Some(path))
    }

    /// No world can do the step, so each writes down once more what it has.
    pub fn stay(&mut self, key: &StepKey) {
        let last = self.here.as_ref();
        let Some(last) = last.and_then(|here| self.steps.get(&here.key)) else {
            // Every scene begins with `open`, so there is always one.
            self.is_over = true;
            return;
        };
        let again = RecordedStep {
            possible: false,
            operations: vec![],
            ..last.clone()
        };
        self.keep(key, again);
    }

    /// `false`: there is no room for it, and the world is over.
    fn keep(&mut self, key: &StepKey, step: RecordedStep) -> bool {
        let page = step.page.as_ref().map_or(0, |page| page.body.len());
        let bytes = page + step.styles.values().map(Vec::len).sum::<usize>();
        if !self.has_room(bytes) {
            (self.is_over, self.is_full) = (true, true);
            return false;
        }
        self.bytes += bytes;
        self.steps.insert(key.clone(), step);
        true
    }

    fn has_room(&self, bytes: usize) -> bool {
        self.bytes + bytes <= self.limits.bytes
    }

    /// Follows every redirect with a GET. `None`: the machine is gone, or the time is over.
    async fn send(
        &self,
        person: &PersonId,
        mut request: Request,
        operations: &mut Vec<DataOperation>,
    ) -> Result<Option<(Route, End)>, StoreError> {
        let mut redirects = 0;
        loop {
            let time = self.outside.clock.now().since(self.begin);
            if time > self.limits.time.as_secs() {
                return Ok(None);
            }
            let observations = &self.outside.observations;
            let sent = request.to_send();
            let (page, form_id) = match observations.visit(self.app, person, &sent).await {
                Ok(seen) => {
                    operations.extend(seen.operations);
                    (seen.page, seen.form_id)
                }
                Err(VisitError::NotShown { .. }) => {
                    return Ok(Some((request.path, End::None(NoPage::NotShown))));
                }
                Err(VisitError::Dial(DialError::TooLarge)) => {
                    return Ok(Some((request.path, End::TooLarge)));
                }
                Err(VisitError::Dial(DialError::NoAnswer { .. })) => {
                    return Ok(Some((request.path, End::None(NoPage::NoAnswer))));
                }
                Err(VisitError::NotATest | VisitError::Dial(DialError::NotReached { .. })) => {
                    return Ok(None);
                }
                Err(VisitError::Store(error)) => return Err(error),
            };
            let Some(to) = redirects_to(&page) else {
                return Ok(Some((request.path, End::Page(page, form_id))));
            };
            // These two ask to send the form again.
            let wants_form = request.form.is_some() && matches!(page.status, 307 | 308);
            let to = destination(&request.path, to);
            let Some(to) = to.filter(|_| !wants_form && redirects < MAX_REDIRECTS) else {
                return Ok(Some((request.path, End::None(NoPage::NotShown))));
            };
            redirects += 1;
            request = Request {
                path: to,
                form: None,
                is_style: request.is_style,
            };
        }
    }

    /// Each file once, by the address that the page or the file names. `size` is that of the page.
    async fn styles(
        &self,
        person: &PersonId,
        ahead: Vec<Route>,
        mut size: usize,
        operations: &mut Vec<DataOperation>,
    ) -> Result<Styles, StoreError> {
        let mut ahead = VecDeque::from(ahead);
        let mut asked = BTreeSet::new();
        let mut files = BTreeMap::new();
        while let Some(address) = ahead.pop_front() {
            if asked.contains(&address) {
                continue;
            }
            // Also those that are not there, or a page could keep us busy with them.
            if asked.len() == self.limits.styles {
                return Ok(Styles::TooMuch);
            }
            asked.insert(address.clone());
            let request = Request {
                path: address.clone(),
                form: None,
                is_style: true,
            };
            let Some((at, end)) = self.send(person, request, operations).await? else {
                return Ok(Styles::Over);
            };
            match end {
                End::Page(file, _) if styles::is_used(&file) => {
                    size += file.body.len();
                    if !self.has_room(size) {
                        return Ok(Styles::Full);
                    }
                    ahead.extend(styles::of_file(&file.body, &at));
                    files.insert(address.to_string(), file.body);
                }
                End::Page(..) | End::None(NoPage::NotShown) => {}
                End::TooLarge => return Ok(Styles::TooMuch),
                End::None(NoPage::NoAnswer) => return Ok(Styles::NoAnswer(at)),
            }
        }
        Ok(Styles::All(files))
    }
}

/// It stands where a page had `FORM_ID` by itself. None of its ends can become a part of that word again.
const NOT_FROM_US: &str = "(our word)";

/// The page with `FORM_ID` in the place of the form ID that it was given. Nothing gets longer by this.
fn with_our_word(page: Page, given: Option<&FormId>) -> Page {
    let mut body = Vec::with_capacity(page.body.len());
    let mut left = &*page.body;
    while let Some((first, rest)) = left.split_first() {
        let after = given.and_then(|given| left.strip_prefix(given.as_str().as_bytes()));
        if let Some(after) = after {
            body.extend_from_slice(FORM_ID.as_bytes());
            left = after;
        } else if let Some(after) = left.strip_prefix(FORM_ID.as_bytes()) {
            body.extend_from_slice(NOT_FROM_US.as_bytes());
            left = after;
        } else {
            body.push(*first);
            left = rest;
        }
    }
    Page { body, ..page }
}

/// The reader of pages gives up on it, as it would on the real one. This one is small, so many of them take
/// little room.
fn too_much(status: u16, headers: Vec<(String, String)>) -> Page {
    let body = "<div>".repeat(300).into_bytes();
    Page {
        status,
        headers,
        body,
    }
}
