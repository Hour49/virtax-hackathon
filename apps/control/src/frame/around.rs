//! The pages with the app in them: one closed frame, and our bar above it.

use super::answers::{Page, hidden};
use super::html::escape;
use super::who::sign_out_form;
use super::{
    Answer, Frame, NORMAL_APP, Or, SANDBOX, SESSION_COOKIE, SIGN_OUT, TRIAL_NO, TRIAL_YES,
};
use crate::router::{Show, View, ViewError, cookie};
use http::{Request, StatusCode};
use yours_core::choice::Notice;
use yours_core::ports::live::Session;
use yours_core::serves::{AppVersion, World};

impl Frame {
    pub(super) async fn outer_page(&self, request: &Request<Vec<u8>>, show: Show) -> Or<Answer> {
        let key = cookie(request.headers(), SESSION_COOKIE);
        let Some(session) = self.known(key).await? else {
            return Ok(self.sign_in_page(request));
        };
        let person = &session.person;
        let access = self.outside.live.access(&World::Live, person).await;
        let access = access.map_err(|error| self.failed(&error))?;
        let view = match self.outside.router.view(&session.key, show).await {
            Ok(view) => view,
            Err(ViewError::NoSession) => return Ok(self.sign_in_page(request)),
            Err(error) => return Err(self.failed(&error)),
        };

        let link = |to: &str, text: &str| format!("<a href=\"{}\">{text}</a>", escape(to));
        let mut links = Vec::new();
        let has_version = access
            .as_ref()
            .is_some_and(|access| *access.version() != AppVersion::Main);
        match show {
            Show::NormalApp => links.push(link("/", "Back to my app")),
            Show::Current | Show::Trial => {
                links.push(link("/", "Open again"));
                if has_version {
                    links.push(link(NORMAL_APP, "Normal app"));
                }
            }
        }
        let now = self.outside.clock.now();
        if access.is_some_and(|access| access.trial_at(now).is_some()) {
            links.push(link(
                &format!("{}/", self.origin("try")),
                "Try your new version",
            ));
        }
        links.push(link(&format!("{}/", self.origin("manage")), "My wishes"));
        let notice = view.notice.map_or("", |notice| match notice {
            Notice::VersionCannotStart => {
                "<p class=\"notice\" role=\"status\">Your version could not start, so this is the normal app.</p>"
            }
            Notice::VersionLeftBehind(_) => {
                "<p class=\"notice\" role=\"status\">The app was updated, and your version could not come along. This is the normal app. Your wish and everything you saved are kept.</p>"
            }
            // Not built yet.
            Notice::VersionCameAlong | Notice::OldVersionStays(_) | Notice::AppUpdated => "",
        });
        let bar = format!(
            "<header class=\"bar\"><p>You are <strong>{}</strong></p><nav aria-label=\"Our links\">{}\
             <form method=\"post\" action=\"{SIGN_OUT}\">{}<button>Sign out</button></form></nav></header>{notice}",
            escape(self.name_of(person)),
            links.concat(),
            hidden(&sign_out_form(session.key.expose())),
        );
        let title = match show {
            Show::NormalApp => "The normal app",
            Show::Current | Show::Trial => "Your app",
        };
        Ok(self.around(&view, title, &bar))
    }

    /// Yes and no are links: `manage` asks once more before it changes anything.
    pub(super) async fn trial_page(&self, session: &Session) -> Or<Answer> {
        let person = &session.person;
        let access = self.outside.live.access(&World::Live, person).await;
        let access = access.map_err(|error| self.failed(&error))?;
        let now = self.outside.clock.now();
        let trial = access.as_ref().and_then(|access| access.trial_at(now));
        let trial = trial.ok_or_else(|| self.no_trial())?;
        let version = self.outside.ledger.version(&trial.version).await;
        let version = version.map_err(|error| self.failed(&error))?;
        // A yes to something that we can't name would be a guess.
        let version = version.ok_or_else(|| self.failed(&"the version of a trial is not known"))?;
        let view = match self.outside.router.view(&session.key, Show::Trial).await {
            Ok(view) => view,
            Err(ViewError::NoTrial) => return Err(self.no_trial()),
            Err(error) => return Err(self.failed(&error)),
        };
        let (app, manage) = (self.origin("app"), self.origin("manage"));
        let bar = format!(
            "<header class=\"bar trial\"><h1>You are trying a new version</h1><p>Your wish was:</p>\
             <blockquote tabindex=\"0\" aria-label=\"Your wish\">{}</blockquote>\
             <p>Look around, then decide. Until you say yes, your own app stays as it is.</p>\
             <nav aria-label=\"Your decision\">\
             <a class=\"button main\" href=\"{}{TRIAL_YES}\">Yes, keep it</a>\
             <a class=\"button\" href=\"{}{TRIAL_NO}\">No, remove it</a>\
             <a href=\"/\">Open again</a><a href=\"{}/\">Decide later</a></nav></header>",
            escape(version.words.as_str()),
            escape(&manage),
            escape(&manage),
            escape(&app),
        );
        Ok(self.around(&view, "Try your new version", &bar))
    }

    fn no_trial(&self) -> Box<Answer> {
        let body = format!(
            "<main><h1>You are not trying a new version</h1>\
             <p>There is none, or the time to try it is over. Your own app is as it was.</p>\
             <p><a class=\"button main\" href=\"{}/\">Go to my app</a></p></main>",
            escape(&self.origin("app"))
        );
        Box::new(self.page(&Page {
            status: StatusCode::NOT_FOUND,
            title: "No new version",
            body,
            frames: None,
        }))
    }

    /// The closed frame with the app, below our bar. The policy names its address and no other.
    fn around(&self, view: &View, title: &str, bar: &str) -> Answer {
        let origin = format!("{}://{}", self.settings.scheme, view.address);
        let body = format!(
            "<div class=\"app\">{bar}<iframe title=\"The app\" sandbox=\"{}\" src=\"{}{}\"></iframe></div>",
            SANDBOX.join(" "),
            escape(&origin),
            escape(view.enter.expose())
        );
        self.page(&Page {
            status: StatusCode::OK,
            title,
            body,
            frames: Some(&origin),
        })
    }
}
