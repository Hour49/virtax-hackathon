//! The kept pages in their closed frames, each on a random address of its own (spec 03, "Two pages side by
//! side"). A version wrote them, so nothing here is on `manage`.

use crate::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{Request, Response};
use std::sync::Arc;
use std::time::Duration;
use yours_core::ids::{BuildHash, UpdateId, VersionId};
use yours_core::ports::kept_pages::KeptPages;
use yours_core::ports::system::{Clock, Ids};
use yours_core::secret::Secret;

/// The words in `sandbox`, for the frame and in the policy of the page. No scripts and no forms. With
/// `allow-same-origin` the page has its own random address, so the cookie for its style files works.
pub const SANDBOX: &str = "allow-same-origin";

/// Everything that they reach outside of themselves.
#[derive(Clone)]
pub struct Outside {
    pub kept: Arc<dyn KeptPages>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// Every address that is none of these pages goes there: the router.
    pub router: Arc<dyn Site>,
}

#[derive(Debug, Clone)]
pub struct Settings {
    /// As in the settings of the router.
    pub scheme: String,
    pub host: String,
    /// How long the code works that opens a page. (guess)
    pub code_life: Duration,
    /// How long an address is there. A page that is open stays open after it. (guess)
    pub life: Duration,
    /// So many addresses at once. One more ends the oldest. (guess)
    pub most: usize,
}

impl Settings {
    pub fn new(scheme: &str, host: &str) -> Self {
        Self {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            code_life: Duration::from_secs(60),
            life: Duration::from_secs(10 * 60),
            most: 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
}

/// One page of those that are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Which {
    pub update: UpdateId,
    pub version: VersionId,
    pub build: BuildHash,
    /// Its place in `Differs::pairs`.
    pub pair: usize,
    pub side: Side,
}

/// For a frame on our page.
#[derive(Debug, Clone)]
pub struct Address {
    /// With the scheme and without a slash at the end. `frame-src` names it.
    pub origin: String,
    /// The path and query to open first. The code in it works once.
    pub enter: Secret<String>,
}

/// It stands before the router. It remembers only which page an address is for, and reads the page again for
/// each request: when an update is cleared up, nothing of it can be opened any more.
pub struct ShownPages {
    outside: Outside,
    settings: Settings,
}

impl ShownPages {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self { outside, settings }
    }

    /// A new address for this page. Whoever asks has made sure that it is the owner who will see it.
    pub fn address(&self, _which: Which) -> Address {
        // Not built yet.
        Address {
            origin: format!(
                "{}://not-built.{}",
                self.settings.scheme, self.settings.host
            ),
            enter: Secret::new("/".to_owned()),
        }
    }
}

impl Site for ShownPages {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        self.outside.router.answer(request)
    }

    fn before_the_body(&self, head: &Parts) -> Option<Response<Vec<u8>>> {
        self.outside.router.before_the_body(head)
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        self.outside.router.in_place_of_an_answer(head, why)
    }
}
