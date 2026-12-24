//! Our page around the app: sign-in, the closed frame and the trial bar (spec 03).
//!
//! `Frame` answers `app.<host>` and `try.<host>`, and tells the pages on `manage.<host>` who asks.
//! `Pages` is what we say inside the frame in place of the app. No page of ours has a script, so the
//! policy of each can forbid all of them.

use crate::router::{OurPage, OurPages, Router};
use http::{Request, Response, StatusCode};
use std::sync::Arc;
use std::time::Duration;
use yours_core::ids::PersonId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, Session};
use yours_core::ports::system::{Clock, Ids};

/// The words in `sandbox`. `allow-same-origin` gives the app its own random address back, not ours.
pub const SANDBOX: [&str; 3] = ["allow-forms", "allow-same-origin", "allow-scripts"];
/// On `app.<host>`: `POST` with the field `person`.
pub const SIGN_IN: &str = "/sign-in";
/// On `app.<host>`: `POST`.
pub const SIGN_OUT: &str = "/sign-out";
/// On `app.<host>`: the main app, also for a person with a version.
pub const NORMAL_APP: &str = "/normal";
/// On `manage.<host>`. The trial bar only leads there, and `manage` asks once more before it changes
/// anything.
pub const TRIAL_YES: &str = "/trial/yes";
pub const TRIAL_NO: &str = "/trial/no";
/// The hidden field of each of our forms.
pub const FORM_ID: &str = "_form_id";

/// One of the invented people that a visitor can choose. There are no passwords.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPerson {
    pub id: PersonId,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Settings {
    /// The same as in the router's settings.
    pub scheme: String,
    /// The same as in the router's settings: with the port if it is not the usual one.
    pub host: String,
    pub people: Vec<TestPerson>,
    /// How long a session lasts. (guess)
    pub session_life: Duration,
    /// How long a code works that carries a session from `app` to `try` or `manage`. (guess)
    pub code_life: Duration,
    /// So many codes wait for one person, over all browsers. One more ends the oldest of theirs. (guess)
    pub person_codes: usize,
    /// So many codes wait for everybody. One more ends the oldest of all. (guess)
    pub all_codes: usize,
}

impl Settings {
    pub fn new(scheme: &str, host: &str, people: Vec<TestPerson>) -> Self {
        Self {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            people,
            session_life: Duration::from_secs(7 * 24 * 60 * 60),
            code_life: Duration::from_secs(60),
            person_codes: 8,
            all_codes: 256,
        }
    }
}

/// Everything that our page reaches outside of itself.
#[derive(Clone)]
pub struct Outside {
    /// It holds the sessions. The adapter stores only the hash of a key.
    pub live: Arc<dyn LiveStore>,
    /// For the words of the wish in the trial bar.
    pub ledger: Arc<dyn Ledger>,
    pub router: Arc<Router>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

/// A person signs in on `app.<host>` only, and each address has a cookie of its own. `try` and
/// `manage` get the session with a code that works once, for a minute, and only in the browser that
/// asked for it.
///
/// The codes are all that it keeps in memory, up to the limits in `Settings`. The sign-in page keeps
/// nothing: nobody knows yet who asks, so strangers would use up any limit for everybody.
pub struct Frame {
    _outside: Outside,
    _settings: Settings,
}

impl Frame {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self {
            _outside: outside,
            _settings: settings,
        }
    }

    /// For `app.<host>` and `try.<host>`. The caller has limited the size of the body.
    pub async fn answer(&self, _request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        not_built()
    }

    /// Who asks for a page on `manage.<host>`. `Err` is the answer to give: on the way to a session,
    /// or because the store failed.
    pub async fn session(
        &self,
        _request: &Request<Vec<u8>>,
    ) -> Result<Session, Box<Response<Vec<u8>>>> {
        Err(Box::new(not_built()))
    }
}

fn not_built() -> Response<Vec<u8>> {
    let mut answer = Response::new(b"not built yet".to_vec());
    *answer.status_mut() = StatusCode::NOT_IMPLEMENTED;
    answer
}

/// The pages in the frame that are ours. They come from the app's address, so they must not ask for
/// anything that a hostile page there could ask for too, such as a password.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pages;

impl OurPages for Pages {
    fn html(&self, _page: &OurPage) -> Vec<u8> {
        b"not built yet".to_vec()
    }
}
