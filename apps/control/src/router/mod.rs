//! The router: sessions, random addresses, choice of version, the gate and headers (spec 03).
//!
//! `site` is the way in from the shell, which bounds HTTP input; `views` authenticates an address and
//! its one-use entry code;
//! `forms` validates saves; `admission` bounds each session and the process; `gate` holds whole
//! requests before `routing` reads current rights.
//! `request` then leases a machine, opens a pass and calls the dialer. `headers` filters the whole
//! answer before adding browser protection. Drop guards close passes, return leases and release
//! admission on every exit, including cancellation. No state lock crosses an await.
//!
//! Only random addresses are served here. The outer frame and manage pages live elsewhere.

mod admission;
pub(crate) mod forms;
mod gate;
pub(crate) mod headers;
mod no_machine;
mod request;
mod routing;
mod site;
mod views;

#[cfg(test)]
mod limits_tests;

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use yours_core::choice::Notice;
use yours_core::formats::pass::Pass;
use yours_core::ids::{FormId, PersonId, ReleaseId, RequestId};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::guest::Dialer;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState, StoreError};
use yours_core::ports::router::PageGate;
use yours_core::ports::system::{Clock, Ids};
use yours_core::secret::Secret;
use yours_core::serves::AppVersion;
use yours_core::version::WishWords;

pub(crate) use forms::field;
pub(crate) use headers::{address, is_a_path, single};
pub(crate) use views::cookie;

/// The only headers of the browser that the app gets. The router adds `x-app-pass` and
/// `x-app-form-id`.
pub const TO_THE_APP: [&str; 3] = ["accept", "accept-language", "content-type"];
/// The only headers of the app that the browser gets. The router checks `location`, and adds the
/// browser protection.
pub const TO_THE_BROWSER: [&str; 2] = ["content-type", "location"];

/// After so many seconds, the browser asks again for a page that waits for something of ours to start.
pub(crate) const AGAIN: &str = "5";

/// Everything that the router reaches outside of itself.
#[derive(Clone)]
pub struct Outside {
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    pub fleet: Arc<dyn Fleet>,
    pub dialer: Arc<dyn Dialer>,
    pub passes: Arc<dyn Passes>,
    pub pages: Arc<dyn OurPages>,
    /// For passes, forms and sessions. Waiting uses tokio's time, which never goes back.
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

/// A page request that is on its way to a machine.
#[derive(Debug, Clone)]
pub struct OpenPage {
    pub pass: Pass,
    /// The form that was sent with it. The data service compares it with the header of a save.
    pub form: Option<FormId>,
    /// `false` for a page view: a GET cannot save.
    pub may_write: bool,
}

/// Signs passes and knows which page requests are open. `crates/access` does it.
pub trait Passes: Send + Sync {
    /// The value of `x-app-pass`. The pass is valid until `close`.
    fn open(&self, page: &OpenPage) -> Result<Secret<String>, PassError>;
    /// The page is over: answered, failed or cancelled. The router asks before it shows the app's
    /// answer, because the app cannot know: its machine hears "refused" for everything.
    fn close(&self, request: &RequestId) -> Ended;
}

/// What we know ourselves about a page request that is over. Nothing of it comes from the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "the person has to hear that a save is uncertain"]
pub struct Ended {
    pub saves: Saves,
    /// We gave up a read of this page because its time was over.
    pub data_took_too_long: bool,
}

/// What became of the saves of one page request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "the person has to hear that a save is uncertain"]
pub enum Saves {
    /// We know of each one whether it was saved. Also when there was none.
    Known,
    /// The same, and we refused at least one, because this version saved too much today.
    TooMany,
    /// The same, and at least one was refused, because a trial doesn't save that.
    NotInATrial,
    /// At least one got no answer from the database, or is still running.
    Uncertain,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the pass could not be made: {why}")]
pub struct PassError {
    pub why: String,
}

/// What we say ourselves in the frame, in place of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OurPage {
    /// A wrong origin, or a request that no browser sends.
    Refused,
    /// We don't know this view, or the key doesn't fit, for example after a restart of ours. Nothing was sent. It is the
    /// same for everybody and every address, so nobody learns whether there is such a view.
    NotOpen,
    /// The session of this view is over: they signed out, chose another person, or it was too long ago. Nothing was sent.
    SignedOut { typed: Option<Typed> },
    /// The request is over a limit: its bytes, its headers or the number of its fields. Nothing was sent,
    /// and the text is not here.
    TooLarge,
    /// The request did not come completely in time. Nothing was sent, and the text is not here.
    TooSlow,
    /// This address is over: the person has another version, epoch or trial now. Our page around the
    /// frame has to open a new one.
    Moved,
    /// This address is over because another release is live now. "The app was updated, ..." Our page around
    /// the frame has to open a new one.
    AfterUpdate { notice: Notice },
    /// The machine is not ready yet, or there is no room for it. Nothing was sent.
    Starting { typed: Option<Typed> },
    /// "One moment, we are updating." Nothing was sent.
    Updating { typed: Option<Typed> },
    /// The page could not be shown, or nothing was sent. For a version, we offer to open it in the
    /// normal app.
    Failed {
        offers_normal_app: bool,
        typed: Option<Typed>,
    },
    /// "This is taking longer than usual." A page view whose data took too long. Nothing can have been saved.
    /// `loads_again`: the browser asks once more by itself.
    SlowData { loads_again: bool },
    /// "We don't know whether this was saved. Please look before you send it again." The app gave no
    /// good answer to a save, or `Passes::close` said `Uncertain`. We never send it again.
    SaveUnknown { typed: Typed },
    /// "This version has saved too much today. Your last change was not saved." The app heard only "refused".
    TooManySaves { typed: Typed },
    /// "This is only a trial." At least one save has to wait for the yes. The app heard only "refused", and what the
    /// trial does save can be saved, also from the same form.
    NotInATrial { typed: Typed },
    /// Nothing was sent, and it has to be sent from a new page.
    GivenBack { why: GivenBack, typed: Typed },
    /// In the frame in which somebody points at a place: only the known names are places, and nothing else is there.
    NoSuchPlace,
}

/// The fields of a save, in order and without our form ID. Every page of ours that stands in place of a
/// save shows them again, so that a person doesn't lose what they typed. `None`: it was a page view.
///
/// Only a save that we did not read completely has no text here: `TooLarge` and `TooSlow`. Those pages
/// say that nothing was saved, and that "back" has the text only in some browsers (not in Firefox).
///
/// It prints only how many fields there are, so that no log shows what somebody wrote.
#[derive(Clone, PartialEq, Eq)]
pub struct Typed(pub Vec<(String, String)>);

impl fmt::Debug for Typed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Typed({} fields)", self.0.len())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GivenBack {
    /// "The app was updated, please check and send again."
    AppUpdated,
    /// The form is unknown, too old, or not from this view.
    FormOver,
}

impl OurPage {
    pub fn status(&self) -> u16 {
        match self {
            Self::Refused => 403,
            Self::Moved
            | Self::AfterUpdate { .. }
            | Self::GivenBack { .. }
            | Self::NotInATrial { .. } => 409,
            Self::NoSuchPlace => 404,
            Self::TooSlow => 408,
            Self::TooLarge => 413,
            Self::NotOpen | Self::SignedOut { .. } => 403,
            Self::TooManySaves { .. } => 429,
            Self::Failed { .. } | Self::SaveUnknown { .. } => 502,
            Self::Starting { .. } | Self::Updating { .. } | Self::SlowData { .. } => 503,
        }
    }
}

/// Turns our pages into HTML (W1-16).
pub trait OurPages: Send + Sync {
    fn html(&self, page: &OurPage) -> Vec<u8>;
}

pub use request::NoPage;
pub use views::PointedAt;

/// What our page wants to show in its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    /// On `app`: what the person uses now.
    Current,
    /// On `try`.
    Trial,
    /// On `app`: the main app, although the person has a version. It is the way out of a broken one.
    NormalApp,
}

/// What an open view shows, for the panel beside its frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InFrame {
    pub show: Show,
    /// What the person uses or tries.
    pub version: AppVersion,
    /// What answers. It is the normal app if that version can't start.
    pub displayed: AppVersion,
    /// The app itself has shown a page there. Until its machine is there, the frame has a page of ours.
    pub has_shown: bool,
}

/// A new view: one session, person, version and epoch on a random address of its own.
#[derive(Debug, Clone)]
pub struct View {
    /// `<label>.<host>`. Besides it, `frame-src` may only name those that the same page of ours had in this browser before.
    pub address: String,
    pub show: Show,
    /// The path and query to open first. It ends with a code that works once and becomes a cookie.
    pub enter: Secret<String>,
    pub notice: Option<Notice>,
    /// The wish in its author's own words, if this view shows a version. `None`: the main app, also in place
    /// of a version that cannot start.
    pub words: Option<WishWords>,
    /// Whose wish that is, if it is somebody else's (spec 13).
    pub made_by: Option<PersonId>,
    /// The live release, so that our page can tell if this browser saw another one before.
    pub release: ReleaseId,
    /// The address of the second frame, in which somebody can point at a place. `None` on `try`: the wish is made already.
    pub point: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ViewError {
    #[error("nobody is signed in with this session")]
    NoSession,
    #[error("the person is not trying a version, or the time is up")]
    NoTrial,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the ledger: {0}")]
    Ledger(#[from] yours_core::ports::ledger::LedgerError),
}

/// The starting values are from spec 03. Those marked with (guess) are ours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// `https`. Without a certificate, on `*.localhost`, `http`.
    pub scheme: String,
    /// What comes after the label, with the port if it is not the usual one.
    pub host: String,
    pub request_bytes: usize,
    pub answer_bytes: usize,
    /// How long one look into the database may take. (guess)
    pub request_time: Duration,
    /// How long the app may take to answer. Less than the life of a pass. (guess)
    pub answer_time: Duration,
    pub machine_time: Duration,
    pub gate_time: Duration,
    /// How long running saves may go on when the gate closes. Then their pass ends.
    pub save_time: Duration,
    /// How long a copy waits for running saves. Then they go on, and the database refuses them.
    pub hold_time: Duration,
    /// How many requests may wait at the gate.
    pub gate_places: usize,
    /// Running and waiting requests together, across all views of one session.
    pub session_requests: usize,
    /// How long the code in `View::enter` works. (guess)
    pub code_life: Duration,
    pub form_life: Duration,
    /// The app's own pages may run scripts. `false` for the class app: it has none, so one that runs there came
    /// from what somebody typed. An app that needs scripts says so where it is started, and nothing that a
    /// version answers can change it.
    pub app_has_scripts: bool,
}

impl Settings {
    pub fn new(scheme: &str, host: &str) -> Self {
        Self {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            request_bytes: 1 << 20,
            answer_bytes: 5 << 20,
            request_time: Duration::from_secs(10),
            answer_time: Duration::from_secs(30),
            machine_time: Duration::from_secs(10),
            gate_time: Duration::from_secs(10),
            save_time: Duration::from_secs(5),
            hold_time: Duration::from_secs(1),
            gate_places: 200,
            session_requests: 16,
            code_life: Duration::from_secs(60),
            form_life: Duration::from_secs(24 * 60 * 60),
            app_has_scripts: false,
        }
    }
}

/// Views and forms are only in its memory. After a restart, our page opens a new view.
pub struct Router {
    outside: Outside,
    settings: Settings,
    views: std::sync::Mutex<views::Views>,
    gate: gate::Gate,
    requests: admission::Requests,
    no_machine: no_machine::NoMachine,
}

impl Router {
    /// The gate starts as the live database says, so it is closed after a crash during a switch. If
    /// the database does not say, it is closed too.
    pub async fn start(outside: Outside, settings: Settings) -> Self {
        let state = tokio::time::timeout(
            settings.request_time,
            outside.release.gate(&yours_core::serves::World::Live),
        )
        .await;
        let closed = !matches!(state, Ok(Ok(yours_core::ports::live::Gate::Open)));
        Self {
            outside,
            settings,
            views: std::sync::Mutex::default(),
            gate: gate::Gate::new(closed),
            requests: admission::Requests::default(),
            no_machine: no_machine::NoMachine::default(),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }
}

/// The switch and the copy close the database's gate only after this one.
impl PageGate for Router {
    fn close(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.gate.close(self.settings.save_time))
    }

    fn open(&self) {
        self.gate.open();
    }

    fn hold_saves(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.gate.hold_saves(self.settings.hold_time))
    }

    fn let_saves_go(&self) {
        self.gate.let_saves_go();
    }
}
