//! The owner begins an update, sees how far it is, and stops it (spec 03, "The owner's page about updates").

mod ended;
mod have_read;
mod look;
pub mod shown;
mod words;

use crate::frame::{Frame, ManagePage, Says};
use crate::router::field;
use crate::shell::site::{Answered, Site};
use crate::updates::{OwnersUpdate, Standing};
use http::{Method, Request, Response};
use shown::ShownPages;
use std::num::NonZeroU8;
use std::sync::Arc;
use words::{Button, Versions};
use yours_core::Answer;
use yours_core::ids::{PersonId, ReleaseId};
use yours_core::ports::kept_pages::KeptPages;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::Session;
use yours_core::ports::system::Clock;
use yours_core::version::{UpdateRecord, UpdateState};
use yours_updates::run::{NotDone, Stands, Updates};

/// On `manage.<host>`: the page.
pub const UPDATES: &str = "/updates";
/// `POST` with the field `RELEASE`.
pub const BEGIN: &str = "/updates/begin";
/// `POST`.
pub const STOP: &str = "/updates/stop";
/// `POST`: go on without an answer.
pub const GO_ON: &str = "/updates/go-on";
/// The two pages of a question side by side, with the field `VERSION` in the query.
pub const LOOK: &str = "/updates/look";
/// `POST` with the field `VERSION`: the new page is fine.
pub const FINE: &str = "/updates/fine";
/// The same, and in place of it if something of the question could not be shown: the yes is to that too.
pub const FINE_UNSEEN: &str = "/updates/fine-unseen";
/// `POST` with the field `VERSION`: it is not, so the version is built again if a try is left. Not if its check
/// proves nothing: another build has the same one.
pub const NOT_FINE: &str = "/updates/not-fine";
/// `POST`: the owner has read which wishes nobody has seen with live data (`NotSeen::check_step`). One button for the whole
/// list that was shown.
pub const HAVE_READ: &str = "/updates/have-read";
/// What the owner reads in place of the two pages, if they are too large, missing or can't be read.
pub const NOT_SHOWN: &str = "We can't show you the two pages.";
/// The button of `FINE_UNSEEN`.
pub const YES_UNSEEN: &str = "Yes, also to what I have not seen";
/// In the list, after such a yes.
pub const SAID_YES_UNSEEN: &str = "The owner said yes, also to pages that could not be shown.";
/// What they read there if the question is only about the check of the wish.
pub const NO_PAGE: &str = "The comparison found no page that looks different.";
/// At each pair with a step that reads a list in smaller pieces, because no page shows that.
pub const IN_PIECES: &str = "The two pages can look the same. This version reads a list in smaller pieces now, so please look \
                             if anything is missing.";
/// At the top, after "it looks different": also if nobody knows which of the two it is.
pub const OR_IN_PIECES: &str = ", or it reads a list in smaller pieces";
/// Over the places of what could not be shown. If a list is read in smaller pieces there, that page can look the same.
pub const WHAT_ELSE: &str = "What else is different";
/// The field with the ID of the version that people use now.
pub const VERSION: &str = "version";
/// The field with the ID of the release.
pub const RELEASE: &str = "release";
/// While an update is going on, the page loads itself again after so many seconds. (guess)
const AGAIN_AFTER: Option<NonZeroU8> = NonZeroU8::new(5);

/// How the versions of an update stand. `Updates` is the real one.
pub trait Results: Send + Sync {
    fn results<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, Vec<Stands>, NotDone>;
}

impl Results for Updates {
    fn results<'a>(&'a self, update: &'a UpdateRecord) -> Answer<'a, Vec<Stands>, NotDone> {
        Box::pin(Updates::results(self, update))
    }
}

/// Everything that the page reaches outside of itself.
#[derive(Clone)]
pub struct Outside {
    pub frame: Arc<Frame>,
    pub ledger: Arc<dyn Ledger>,
    pub work: Arc<OwnersUpdate>,
    pub results: Arc<dyn Results>,
    pub kept: Arc<dyn KeptPages>,
    pub shown: Arc<ShownPages>,
    /// The same as the work has.
    pub clock: Arc<dyn Clock>,
}

pub struct UpdatePages {
    outside: Outside,
    owners: Vec<PersonId>,
}

/// The updates in the ledger, as one request found them.
struct Rows {
    all: Vec<UpdateRecord>,
}

impl Rows {
    fn open(&self) -> Option<&UpdateRecord> {
        self.all.iter().find(|one| !one.cleared_up)
    }

    /// What this button does, and what it is about. A page shows a button only when it can work, so
    /// nobody has the field for "stop" without an update.
    fn deed(&self, button: &str) -> String {
        if button == BEGIN {
            return format!("{button} {}", self.all.len());
        }
        let update = self.open().map_or("none", |one| one.id.as_str());
        format!("{button} {update}")
    }
}

impl UpdatePages {
    pub fn new(outside: Outside, owners: Vec<PersonId>) -> Self {
        Self { outside, owners }
    }

    async fn page(&self, session: &Session, rows: &Rows) -> Response<Vec<u8>> {
        let standing = self.outside.work.standing();
        let button = |action, text| Button {
            action,
            text,
            field: self.outside.frame.deed_field(session, &rows.deed(action)),
        };
        let Some(update) = rows.open() else {
            let begin = button(BEGIN, "Begin");
            let mut main = words::nothing_open(&rows.all, &begin);
            main += &ended::list(&*self.outside.ledger).await;
            return self.says(session, Says::Fine, "Updates", &main, None);
        };
        let versions = self.versions(update).await;
        let now = self.outside.clock.now();
        let mut main = words::going_on(update, &standing, versions.as_ref(), now);
        main += &self.to_read(session, update, &standing, versions.as_ref());
        if update.state == UpdateState::Migrated
            && matches!(standing, Standing::WaitsForOwner { .. })
        {
            main += &button(GO_ON, "Go on without an answer").form("");
        }
        if can_stop(update.state) {
            main += &button(STOP, "Stop the update").form("");
        }
        main += &words::list(update, versions.as_ref());
        self.says(session, Says::Fine, "Updates", &main, AGAIN_AFTER)
    }

    /// `None`: we can't read them now. The rest of the page is there all the same.
    async fn versions(&self, update: &UpdateRecord) -> Option<Versions> {
        let failed = |error: &dyn std::fmt::Display| {
            tracing::warn!(%error, "the results of an update can't be read");
        };
        let stands = self.outside.results.results(update).await;
        let rows = self.outside.ledger.versions().await;
        Some(Versions {
            stands: stands.map_err(|error| failed(&error)).ok()?,
            rows: rows.map_err(|error| failed(&error)).ok()?,
        })
    }

    fn says(
        &self,
        session: &Session,
        says: Says,
        title: &str,
        main: &str,
        again_after: Option<NonZeroU8>,
    ) -> Response<Vec<u8>> {
        let bar = self.outside.frame.manage_bar(session, UPDATES);
        self.outside.frame.manage_page(&ManagePage {
            says,
            title,
            body: format!("{bar}<main><h1>{title}</h1>{main}{}</main>", words::again()),
            again_after,
        })
    }

    async fn press(
        &self,
        request: &Request<Vec<u8>>,
        session: &Session,
        rows: &Rows,
        button: &str,
    ) -> Response<Vec<u8>> {
        let frame = &self.outside.frame;
        if let Err(answer) = frame.is_deed(request, session, &rows.deed(button)) {
            return *answer;
        }
        let refused = match button {
            BEGIN => {
                let typed = field(request.body(), RELEASE).unwrap_or_default();
                match ReleaseId::new(typed.trim()) {
                    Ok(release) => {
                        let begun = self.outside.work.begin(&release).await;
                        begun.err().map(|error| words::not_begun(&error))
                    }
                    Err(_) => Some(words::no_release_id()),
                }
            }
            STOP => {
                let why = format!("{} stopped it", session.person);
                let stopped = self.outside.work.stop(&why).await;
                stopped.err().map(|error| words::not_stopped(&error))
            }
            _ => {
                let done = self.outside.work.go_without_the_owner().await;
                done.err().map(|error| words::not_gone_on(&error))
            }
        };
        self.done(session, refused)
    }
}

/// The run refuses it in the other states.
fn can_stop(state: UpdateState) -> bool {
    match state {
        UpdateState::Planned
        | UpdateState::Copied
        | UpdateState::Migrated
        | UpdateState::VersionsTested
        | UpdateState::Ready => true,
        UpdateState::Switching | UpdateState::Done | UpdateState::Stopped => false,
    }
}

/// For every address on `manage` that begins with `UPDATES`.
impl Site for UpdatePages {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let frame = &self.outside.frame;
            let session = match frame.session(&request).await {
                Ok(session) => session,
                Err(answer) => return *answer,
            };
            let path = request.uri().path();
            let button = match (request.method(), path) {
                (&Method::GET, UPDATES | LOOK) => None,
                (
                    &Method::POST,
                    BEGIN | STOP | GO_ON | FINE | FINE_UNSEEN | NOT_FINE | HAVE_READ,
                ) => Some(path),
                _ => return frame.manage_has_no_such_page(),
            };
            // Before anything is read, so nobody else can tell that there is such a page.
            if !self.owners.contains(&session.person) {
                return frame.manage_has_no_such_page();
            }
            let rows = match self.outside.ledger.updates().await {
                Ok(all) => Rows { all },
                Err(error) => return frame.manage_failed(&error),
            };
            match button {
                None if path == LOOK => self.look(&request, &session, &rows).await,
                None => self.page(&session, &rows).await,
                Some(button @ (FINE | FINE_UNSEEN | NOT_FINE)) => {
                    self.answers(&request, &session, &rows, button).await
                }
                Some(HAVE_READ) => self.have_read(&request, &session, &rows).await,
                Some(button) => self.press(&request, &session, &rows, button).await,
            }
        })
    }
}
