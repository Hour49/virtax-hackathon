//! Looks around in an app as one person (spec 05, "To look around"): `/` and then every visible link,
//! nearest first, each address once. It sends nothing but GET, so it saves nothing.

use std::collections::{BTreeSet, VecDeque};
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
) -> Result<Look, VisitError> {
    look(observations, clock, machine, person, &BTreeSet::new()).await
}

/// The same, and once more if an error there can be our own silence. An address that has one both times is broken
/// in the app itself, so we have seen it. What the second look finds counts.
pub async fn look_twice(
    observations: &dyn Observations,
    clock: &dyn Clock,
    machine: &MachineId,
    person: &PersonId,
) -> Result<Look, VisitError> {
    let first = look_around(observations, clock, machine, person).await?;
    if first.errors.is_empty() {
        return Ok(first);
    }
    look(observations, clock, machine, person, &first.errors).await
}

async fn look(
    observations: &dyn Observations,
    clock: &dyn Clock,
    machine: &MachineId,
    person: &PersonId,
    of_the_app: &BTreeSet<Route>,
) -> Result<Look, VisitError> {
    let begin = clock.now();
    let mut pages = Vec::new();
    let mut ahead = Ahead::default();
    ahead.add(Route::new("/").ok());
    let mut errors = BTreeSet::new();
    while let Some(address) = ahead.next.pop_front() {
        let is_over = clock.now().since(begin) > MOST_SECONDS;
        if is_over || pages.len() == MOST_ADDRESSES {
            return Ok(Look {
                pages,
                saw_all: false,
                errors,
            });
        }
        let request = PageRequest {
            method: Method::Get,
            path: address.to_string(),
            headers: vec![],
            body: vec![],
        };
        let shows = match observations.visit(machine, person, &request).await {
            Ok(seen) => {
                if can_be_our_silence(seen.page.status) {
                    errors.insert(address.clone());
                }
                let read = yours_pages::read(&seen.page.body);
                if let Some(to) = redirects_to(&seen.page) {
                    ahead.add(destination(&address, to));
                } else if let Ok(page) = &read {
                    links(page).for_each(|to| ahead.add(destination(&address, to)));
                }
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
                return Ok(Look {
                    pages,
                    saw_all: false,
                    errors,
                });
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
        saw_all: errors.is_subset(of_the_app),
        errors,
    })
}

/// The addresses that are still to be opened.
#[derive(Default)]
struct Ahead {
    next: VecDeque<Route>,
    known: BTreeSet<Route>,
}

impl Ahead {
    fn add(&mut self, address: Option<Route>) {
        // One more than we open says that we don't see all of it. The rest only takes up memory.
        let Some(address) = address.filter(|_| self.known.len() <= MOST_ADDRESSES) else {
            return;
        };
        if self.known.insert(address.clone()) {
            self.next.push_back(address);
        }
    }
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
