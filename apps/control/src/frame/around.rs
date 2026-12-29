//! The pages with the app in them: one closed frame, and our bar above it.

use super::answers::Page;
use super::back::remember;
use super::html::escape;
use super::news;
use super::widget::{self, OLD};
use super::wish_news::{self, Line};
use super::{ALLOW_SCRIPTS, Answer, Frame, Or, SANDBOX, SESSION_COOKIE, TRIAL_NO, TRIAL_YES};
use crate::router::{Show, View, ViewError, cookie};
use http::{HeaderMap, Request, StatusCode};
use yours_core::choice::Notice;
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

        // The app comes also when nobody knows anything about their wishes.
        let latest = self.latest_wish(person).await;
        if let Err(error) = &latest {
            tracing::warn!(%error, "our bar can't say anything about a wish");
        }
        let has_no_wish = matches!(latest, Ok(None));
        let latest = latest.ok().flatten();
        // `/normal` was the person's own choice, so it has no news of their version or their wish.
        let line = match show {
            Show::NormalApp => view.notice.map(Line::Update),
            Show::Current | Show::Trial => {
                let now = self.outside.clock.now();
                let trial = access.as_ref().and_then(|access| access.trial_at(now));
                let trial = match trial {
                    Some(trial) => Some(self.line_of_a_trial(person, &trial.version).await),
                    None => None,
                };
                let headers = request.headers();
                let update = news::to_say(headers, person, &view);
                Line::choose(update, trial, latest.as_ref(), headers)
            }
        };
        let mut bar = self.bar(&session, access.as_ref(), show, &view, has_no_wish);
        if let Some(line) = &line {
            bar += &self.line(line).await;
        }
        let title = match show {
            Show::NormalApp => "The normal app",
            Show::Current | Show::Trial => "Your app",
        };
        let mut answer = self.around(request.headers(), &view, title, &bar);
        if show == Show::Current {
            news::was_said(&mut answer, person, &view);
        }
        if let (Some(Line::NotBuilt(_)), Some(wish)) = (&line, &latest) {
            wish_news::was_said(&mut answer, wish);
        }
        Ok(answer)
    }

    /// Yes and no are links: `manage` asks once more before it changes anything.
    pub(super) async fn trial_page(&self, headers: &HeaderMap, session: &Session) -> Or<Answer> {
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
        if view.notice == Some(Notice::TakenBack) {
            return Err(self.taken_back());
        }
        // A sentence of the AI about the wish is for its author.
        let is_own = version.author == *person;
        let (look, whose) = if is_own {
            let look = self.where_to_look(&version.id).await;
            (look, "Your wish was:".to_owned())
        } else {
            let name = escape(self.name_of(&version.author));
            let look = "It sees what you see here.".to_owned();
            (look, format!("<bdi>{name}</bdi> wished for:"))
        };
        let quoted = if is_own { "Your wish" } else { "The wish" };
        let (app, manage) = (self.origin("app"), self.origin("manage"));
        let bar = format!(
            "{}<header class=\"bar trial {OLD}\"><h1>You are trying a new version</h1><p>{whose}</p>\
             <blockquote tabindex=\"0\" aria-label=\"{quoted}\">{}</blockquote>\
             <p>{look} Until you say yes, your own app stays as it is.</p>\
             <nav aria-label=\"Your decision\">\
             <a class=\"button main\" href=\"{}{TRIAL_YES}\">Yes, keep it</a>\
             <a class=\"button\" href=\"{}{TRIAL_NO}\">No, remove it</a>\
             <a href=\"/\">Open again</a><a href=\"{}/\">Decide later</a></nav></header>",
            self.trial_bar(session, &version.words),
            escape(version.words.as_str()),
            escape(&manage),
            escape(&manage),
            escape(&app),
        );
        Ok(self.around(headers, &view, "Try your new version", &bar))
    }

    /// An owner has said no to the change of somebody else while this person tried it.
    fn taken_back(&self) -> Box<Answer> {
        let body = format!(
            "<main><h1>This change was taken back</h1>\
             <p>Nobody can try it any more. Your own app is as it was.</p>\
             <p><a class=\"button main\" href=\"{}{TRIAL_NO}\">Remove it</a>\
             <a class=\"button\" href=\"{}/\">Go to my app</a></p></main>",
            escape(&self.origin("manage")),
            escape(&self.origin("app"))
        );
        Box::new(self.page(&Page {
            status: StatusCode::OK,
            title: "This change was taken back",
            body,
            frames: None,
            script: None,
        }))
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
            script: None,
        }))
    }

    /// The closed frame with the app, below our bar. The policy names its address, those that "back" can bring this browser to, and
    /// on `app` that of the second frame.
    fn around(&self, headers: &HeaderMap, view: &View, title: &str, bar: &str) -> Answer {
        let origin = format!("{}://{}", self.settings.scheme, view.address);
        let earlier = self.earlier(headers, view);
        let mut frames = vec![origin.clone()];
        frames.extend(earlier.iter().map(|label| self.origin(label)));
        let point = view.point.as_ref();
        let point = point.map(|address| format!("{}://{address}", self.settings.scheme));
        frames.extend(point.clone());
        let mut sandbox = SANDBOX.to_vec();
        if self.outside.router.settings().app_has_scripts {
            sandbox.push(ALLOW_SCRIPTS);
        }
        let body = format!(
            "<div class=\"app\">{bar}<div class=\"frames\"><iframe title=\"The app\" sandbox=\"{}\" src=\"{}{}\"></iframe></div></div>{}",
            sandbox.join(" "),
            escape(&origin),
            escape(view.enter.expose()),
            self.widget(point.as_deref()),
        );
        let page = Page {
            status: StatusCode::OK,
            title,
            body,
            frames: Some(&frames.join(" ")),
            script: Some(widget::SCRIPT),
        };
        let mut answer = self.page_with(&page, widget::STYLE);
        remember(&mut answer, view, &earlier);
        answer
    }
}
