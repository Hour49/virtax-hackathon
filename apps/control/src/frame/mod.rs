//! Our page around the app: sign-in, the closed frame and the trial bar (spec 03).
//!
//! `Frame` answers `app.<host>` and `try.<host>`, and tells the pages on `manage.<host>` who asks.
//! `Pages` is what we say inside the frame in place of the app. Only the two pages around the app have a script, the
//! one of the widget (spec 12). The policy of every other page forbids all of them.

mod answers;
mod around;
mod back;
mod bar;
mod codes;
mod door;
mod hop;
mod html;
mod inside;
mod manage;
mod news;
mod site;
mod starting;
mod who;
mod whose;
mod widget;
mod wish_news;

use crate::router::{Router, Show, address};
use codes::{Codes, To};
pub use html::escape;
pub(crate) use html::inside;
use http::{Method, Request, Response, StatusCode};
pub use inside::Pages;
pub use manage::{ManagePage, Says};
pub use starting::{StartStep, StartSteps, Starting};
use std::sync::Arc;
use std::time::Duration;
pub use widget::Place;
use yours_core::access::Role;
use yours_core::ids::{FormId, PersonId};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, Session};
use yours_core::ports::system::{Clock, Ids};

/// The words in `sandbox`. `allow-same-origin` gives the app its own random address back, not ours.
pub const SANDBOX: [&str; 2] = ["allow-forms", "allow-same-origin"];
/// One more word, only if the router's settings say that the app has scripts.
const ALLOW_SCRIPTS: &str = "allow-scripts";
/// On `app.<host>`: `POST` with the field `person`.
pub const SIGN_IN: &str = "/sign-in";
/// On `app.<host>` and `manage.<host>`: `POST`.
pub const SIGN_OUT: &str = "/sign-out";
/// On `app.<host>`: the main app, also for a person with a version.
pub const NORMAL_APP: &str = "/normal";
/// On `manage.<host>`. The trial bar only leads there, and `manage` asks once more before it changes
/// anything.
pub const TRIAL_YES: &str = "/trial/yes";
pub const TRIAL_NO: &str = "/trial/no";
/// The hidden field of each of our forms.
pub const FORM_ID: &str = "_form_id";

/// The key of a `Session`, on each of our three addresses.
pub const SESSION_COOKIE: &str = "__Host-session";
/// On `app`: a number of this browser, so that nobody else can make it send the sign-in form.
const BROWSER_COOKIE: &str = "__Host-browser";
/// On `app`: who saw which release in this browser last.
const TOLD_COOKIE: &str = "__Host-told";
/// On `app`: of which wish this browser has said that it was not built.
const TOLD_WISH_COOKIE: &str = "__Host-told-wish";
/// On `try` and `manage`: a number of this browser and the path that it wants, until its code comes.
const ASK_COOKIE: &str = "__Host-ask";
/// On `app.<host>`: gives the browser a code for the address that asked.
const HAND_OVER: &str = "/_hand-over";
/// On `try.<host>` and `manage.<host>`: takes the code.
const TAKE_CODE: &str = "/_session";
/// More than any address of ours has.
const LONGEST_PATH: usize = 512;

/// One of the invented people that a visitor can choose. There are no passwords.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPerson {
    pub id: PersonId,
    pub name: String,
    /// The sign-in page has a group for each role.
    pub role: Role,
    /// A few words from the school that say who this is, for example "Class 7a". `None`: there is nothing to say.
    pub about: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Settings {
    /// The same as in the router's settings.
    pub scheme: String,
    /// The same as in the router's settings: with the port if it is not the usual one.
    pub host: String,
    pub people: Vec<TestPerson>,
    /// Who has the pages for the owner, so the bar on `manage` leads them there.
    pub owners: Vec<PersonId>,
    /// Text that stands on top of each page of ours, for example what kind of demo this is. `None`: nothing does.
    /// The app in the frame never has it.
    pub sentence: Option<String>,
    /// An AI is set up, so somebody can make a wish. Without one, our bar doesn't ask for it.
    pub has_ai: bool,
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
            owners: vec![],
            sentence: None,
            has_ai: false,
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
    outside: Outside,
    settings: Settings,
    codes: Codes,
}

type Answer = Response<Vec<u8>>;
/// `Err` is the answer to give at once.
type Or<T> = Result<T, Box<Answer>>;

impl Frame {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self {
            codes: Codes::new(settings.person_codes, settings.all_codes),
            outside,
            settings,
        }
    }

    /// For `app.<host>`, `try.<host>` and `<host>` itself. The caller has limited the size of the body.
    pub async fn answer(&self, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        let answer = match address(&request) {
            Ok(host) if self.is_at(host, "app") => self.app(&request).await,
            Ok(host) if self.is_at(host, "try") => self.trial(&request).await,
            Ok(host) if name(host) == name(&self.settings.host) => self.door(&request),
            Ok(_) => Err(self.nothing_here()),
            Err(_) => Err(self.says(
                StatusCode::BAD_REQUEST,
                "We don't understand this address",
                "Please open the app again.",
            )),
        };
        answer.unwrap_or_else(|answer| *answer)
    }

    /// Who asks for a page on `manage.<host>`. `Err` is the answer to give: on the way to a session (303),
    /// because the store failed (502), or, for a form from `manage` itself, because the session has ended
    /// (403).
    pub async fn session(&self, request: &Request<Vec<u8>>) -> Or<Session> {
        if !address(request).is_ok_and(|host| self.is_at(host, "manage")) {
            return Err(self.nothing_here());
        }
        self.arrives(request, To::Manage).await
    }

    async fn app(&self, request: &Request<Vec<u8>>) -> Or<Answer> {
        match (request.method(), request.uri().path()) {
            (&Method::GET, "/") => self.outer_page(request, Show::Current).await,
            (&Method::GET, NORMAL_APP) => self.outer_page(request, Show::NormalApp).await,
            (&Method::GET, HAND_OVER) => self.hand_over(request).await,
            (&Method::POST, SIGN_IN) => self.sign_in(request).await,
            (&Method::POST, SIGN_OUT) => self.sign_out(request).await,
            _ => Err(self.nothing_here()),
        }
    }

    async fn trial(&self, request: &Request<Vec<u8>>) -> Or<Answer> {
        let path = request.uri().path();
        if request.method() != Method::GET || !["/", TAKE_CODE].contains(&path) {
            return Err(self.nothing_here());
        }
        let session = self.arrives(request, To::Try).await?;
        self.trial_page(request.headers(), &session).await
    }

    fn is_at(&self, host: &str, label: &str) -> bool {
        name(host) == name(&self.host(label))
    }

    fn host(&self, label: &str) -> String {
        format!("{label}.{}", self.settings.host)
    }

    /// An address of ours with its scheme, without a slash at the end.
    fn origin(&self, label: &str) -> String {
        format!("{}://{}", self.settings.scheme, self.host(label))
    }

    fn random(&self) -> String {
        FormId::random(self.outside.ids.as_ref()).to_string()
    }
}

/// The name decides, as in the listener. The port may be another one on the way to us.
fn name(host: &str) -> Option<String> {
    host.split(':').next().map(str::to_ascii_lowercase)
}
