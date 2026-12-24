//! The pages with the app in them: one closed frame, and our bar above it.

use super::answers::Page;
use super::html::escape;
use super::news;
use super::whose;
use super::{Answer, Frame, Or, SANDBOX, SESSION_COOKIE, TRIAL_NO, TRIAL_YES};
use crate::router::{Show, View, ViewError, cookie};
use http::{Request, StatusCode};
use yours_core::ports::live::Session;
use yours_core::serves::World;

impl Frame {
    pub(super) async fn outer_page(&self, request: &Request<Vec<u8>>, show: Show) -> Or<Answer> {
        let key = cookie(request.headers(), SESSION_COOKIE);
        let Some(session) = self.known(key).await? else {
            return Ok(self.sign_in_page(request).await);
        };
        let person = &session.person;
        let access = self.outside.live.access(&World::Live, person).await;
        let access = access.map_err(|error| self.failed(&error))?;
        let view = match self.outside.router.view(&session.key, show).await {
            Ok(view) => view,
            Err(ViewError::NoSession) => return Ok(self.sign_in_page(request).await),
            Err(error) => return Err(self.failed(&error)),
        };

        // `/normal` was the person's own choice, so it has no news of their version.
        let notice = match show {
            Show::NormalApp => view.notice,
            Show::Current | Show::Trial => news::to_say(request.headers(), person, &view),
        };
        let notice = notice.map_or_else(String::new, |notice| {
            let says = escape(&news::sentence(notice));
            format!("<p class=\"notice\" role=\"status\">{says}</p>")
        });
        // The app comes also when nobody knows anything about their wishes.
        let latest = self.latest_wish(person).await;
        if let Err(error) = &latest {
            tracing::warn!(%error, "our bar can't say anything about a wish");
        }
        let has_no_wish = matches!(latest, Ok(None));
        let bar = self.bar(&session, access.as_ref(), show, &view, has_no_wish) + &notice;
        let title = match show {
            Show::NormalApp => "The normal app",
            Show::Current | Show::Trial => "Your app",
        };
        let mut answer = self.around(&view, title, &bar, whose::STYLE);
        if show == Show::Current {
            news::was_said(&mut answer, person, &view);
        }
        Ok(answer)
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
        Ok(self.around(&view, "Try your new version", &bar, ""))
    }

    fn no_trial(&self) -> Box<Answer> {
        let body = format!(
            "<main><h1>You are not trying a new version</h1>\
             <p>There is none, you have decided already, or the time to try it is over.</p>\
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
    fn around(&self, view: &View, title: &str, bar: &str, style: &'static str) -> Answer {
        let origin = format!("{}://{}", self.settings.scheme, view.address);
        let body = format!(
            "<div class=\"app\">{bar}<iframe title=\"The app\" sandbox=\"{}\" src=\"{}{}\"></iframe></div>",
            SANDBOX.join(" "),
            escape(&origin),
            escape(view.enter.expose())
        );
        let page = Page {
            status: StatusCode::OK,
            title,
            body,
            frames: Some(&origin),
        };
        self.page_with(&page, style)
    }
}
