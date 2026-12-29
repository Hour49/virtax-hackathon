//! Looks around in an app as one person (spec 05, "To look around"): `/` and then every visible link,
//! nearest first, each address once. It sends nothing but GET, so it saves nothing. A page that the owner calls endless is
//! turned once, to the next month, say, and no further.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use yours_core::formats::Route;
use yours_core::ids::{MachineId, PersonId};
use yours_core::ports::guest::{self, DialError, Method, PageRequest};
use yours_core::ports::system::Clock;
use yours_core::ports::versions::{DataOperation, Observations, VisitError};
use yours_pages::{Page, TooMuch};
use yours_steps::address::destination;

/// The most addresses for one person in one world. A starting value.
pub const MOST_ADDRESSES: usize = 200;
/// No visit begins later than this after the first one. A starting value.
pub const MOST_SECONDS: u64 = 120;
/// So many endless pages may stand on the way to an address, itself included: the first one, and the one after it.
const MOST_ENDLESS: usize = 2;
/// If the plain new app takes longer for one person, our server is too slow for a fair test. A starting value.
pub const FAIR_SECONDS: u64 = MOST_SECONDS / 4;

/// It has people's words, so it is never printed.
pub struct Look {
    /// In the order of the visits.
    pub pages: Vec<Seen>,
    /// `false`: a page gave no answer in time, or one that can be our own silence. Or a limit was reached.
    pub saw_all: bool,
    /// The addresses with an error that can be our own silence.
    pub errors: BTreeSet<Route>,
}

pub struct Seen {
    pub address: Route,
    pub shows: Shows,
}

pub enum Shows {
    /// Also a redirect, or a page with an error.
    Page {
        status: u16,
        /// What a person sees on it, with single spaces.
        text: String,
        operations: Vec<DataOperation>,
    },
    /// The router shows this answer to nobody, or it is too large.
    NotShown,
    /// Too much to read for us, so we don't know what a person sees on it.
    TooMuch,
}

/// The person uses this app in its test world, and the gate there is open. `Err`: our own failure, or the
/// machine is gone. Whoever asked sorts them. After a page without an answer it sends nothing more, and
/// what it saw before counts.
pub async fn look_around(
    observations: &dyn Observations,
    clock: &dyn Clock,
    machine: &MachineId,
    person: &PersonId,
    endless: &BTreeSet<String>,
) -> Result<Look, VisitError> {
    let who = (machine, person);
    look(observations, clock, who, endless, &BTreeSet::new()).await
}

/// The same, and once more if an error there can be our own silence. An address that has one both times is broken
/// in the app itself, so we have seen it. What the second look finds counts.
pub async fn look_twice(
    observations: &dyn Observations,
    clock: &dyn Clock,
    machine: &MachineId,
    person: &PersonId,
    endless: &BTreeSet<String>,
) -> Result<Look, VisitError> {
    let first = look_around(observations, clock, machine, person, endless).await?;
    if first.errors.is_empty() {
        return Ok(first);
    }
    let who = (machine, person);
    look(observations, clock, who, endless, &first.errors).await
}

async fn look(
    observations: &dyn Observations,
    clock: &dyn Clock,
    (machine, person): (&MachineId, &PersonId),
    endless: &BTreeSet<String>,
    of_the_app: &BTreeSet<Route>,
) -> Result<Look, VisitError> {
    let begin = clock.now();
    let mut pages = Vec::new();
    let mut ahead = Ahead::new(endless);
    ahead.starts_with(Route::new("/").ok());
    let mut errors = BTreeSet::new();
    let mut came_to_its_end = true;
    while let Some(address) = ahead.next.pop_front() {
        let is_over = clock.now().since(begin) > MOST_SECONDS;
        if is_over || pages.len() == MOST_ADDRESSES {
            came_to_its_end = false;
            break;
        }
        let shows = match observations.visit(machine, person, &get(&address)).await {
            Ok(seen) => {
                if can_be_our_silence(seen.page.status) {
                    errors.insert(address.clone());
                }
                let read = yours_pages::read(&seen.page.body);
                let mut to = Vec::new();
                if let Some(redirect) = redirects_to(&seen.page) {
                    to.extend(destination(&address, redirect));
                } else if let Ok(page) = &read {
                    to.extend(links(page).filter_map(|link| destination(&address, link)));
                }
                ahead.add(&address, to);
                match read {
                    Ok(page) => Shows::Page {
                        status: seen.page.status,
                        text: page.text().to_owned(),
                        operations: seen.operations,
                    },
                    Err(TooMuch) => Shows::TooMuch,
                }
            }
            Err(VisitError::NotShown { .. } | VisitError::Dial(DialError::TooLarge)) => {
                Shows::NotShown
            }
            Err(VisitError::Dial(DialError::NoAnswer { .. })) => {
                came_to_its_end = false;
                break;
            }
            Err(
                error @ (VisitError::NotATest
                | VisitError::Dial(DialError::NotReached { .. })
                | VisitError::Store(_)),
            ) => return Err(error),
        };
        pages.push(Seen { address, shows });
    }
    Ok(Look {
        pages,
        saw_all: came_to_its_end && errors.is_subset(of_the_app),
        errors,
    })
}

fn get(address: &Route) -> PageRequest {
    PageRequest {
        method: Method::Get,
        path: address.to_string(),
        headers: vec![],
        body: vec![],
    }
}

/// Which addresses are to be opened. That depends on the links alone, and never on their order: another version can have
/// another menu. So each address keeps the way to it with the fewest endless pages, also if that is found later.
struct Ahead<'a> {
    endless: &'a BTreeSet<String>,
    next: VecDeque<Route>,
    /// How many endless pages stand on that way, itself included.
    known: BTreeMap<Route, usize>,
    /// Of the pages that were opened.
    links: BTreeMap<Route, Vec<Route>>,
}

impl<'a> Ahead<'a> {
    fn new(endless: &'a BTreeSet<String>) -> Self {
        Self {
            endless,
            next: VecDeque::new(),
            known: BTreeMap::new(),
            links: BTreeMap::new(),
        }
    }

    fn starts_with(&mut self, address: Option<Route>) {
        if let Some(address) = address {
            self.reach(&address, 0);
        }
    }

    /// `from` was opened, and these are its links.
    fn add(&mut self, from: &Route, links: Vec<Route>) {
        self.links.insert(from.clone(), links);
        let mut changed = vec![from.clone()];
        while let Some(from) = changed.pop() {
            let before = self.known.get(&from).copied().unwrap_or_default();
            for to in self.links.get(&from).cloned().unwrap_or_default() {
                if self.reach(&to, before) {
                    changed.push(to);
                }
            }
        }
    }

    /// `true`: this is a better way to a page that was opened before, so its links have one, too.
    fn reach(&mut self, address: &Route, before: usize) -> bool {
        let count = before + usize::from(self.endless.contains(page_of(address)));
        let known = self.known.get(address).copied();
        if count > MOST_ENDLESS || known.is_some_and(|known| known <= count) {
            return false;
        }
        if known.is_none() {
            // One more than we open says that we don't see all of it. The rest only takes up memory.
            if self.known.len() > MOST_ADDRESSES {
                return false;
            }
            self.next.push_back(address.clone());
        }
        self.known.insert(address.clone(), count);
        self.links.contains_key(address)
    }
}

/// The address without its query, as the owner writes it down.
pub(crate) fn page_of(address: &Route) -> &str {
    let address = address.as_str();
    address.split(['?', '#']).next().unwrap_or(address)
}

/// The app says these when our doorman gave up, and `control` knows nothing of that. It says them for broken code
/// too, so once proves nothing (spec 05, "An error page can be our own silence").
pub(crate) fn can_be_our_silence(status: impl Into<u64>) -> bool {
    matches!(status.into(), 502..=504)
}

/// The same answers as in a check (`contracts/check`).
pub(crate) fn redirects_to(page: &guest::Page) -> Option<&str> {
    let mut headers = page.headers.iter();
    let to = headers.find(|(name, _)| name.eq_ignore_ascii_case("location"));
    to.filter(|_| matches!(page.status, 301 | 302 | 303 | 307 | 308))
        .map(|(_, to)| to.as_str())
}

/// It has a `base`, which moves all its links and forms, so we follow none of them.
pub(crate) fn is_moved(page: &Page) -> bool {
    let mut elements = page.elements().iter();
    elements.any(|element| element.name() == "base" && element.attribute("href").is_some())
}

fn links(page: &Page) -> impl Iterator<Item = &str> {
    let is_moved = is_moved(page);
    let links = page.visible().filter(|element| element.name() == "a");
    links
        .filter(move |_| !is_moved)
        .filter_map(|link| link.attribute("href"))
}
