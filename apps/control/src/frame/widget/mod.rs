//! The wish widget around the app (spec 12): the button at the side, and the closed panel. What stands in the panel is an
//! answer of `manage::wishes`, and `widget.js` puts it there.
//!
//! `point` is for the second frame, in which somebody points at a place.
//!
//! **The script is the same for everybody.** Whatever it needs to know stands in the markup, where every text is escaped.

mod point;

use super::answers::{hidden, protect, set_cookie};
use super::hop::SIGNED_OUT;
use super::html::escape;
use super::manage::{Says, deed_form};
use super::news::REMEMBERED;
use super::whose::short;
use super::{Answer, Frame, Or, SESSION_COOKIE};
use crate::router::{InFrame, NoPage, address, cookie};
use http::{HeaderMap, HeaderValue, Request, Response, StatusCode};
use yours_core::ids::{FormId, Hash, PersonId, VersionId};
use yours_core::ports::live::Session;
use yours_core::version::WishWords;

/// The only script on a page of ours. Only the two pages with the app in them have it.
pub(super) const SCRIPT: &str = include_str!("widget.js");
/// For our page on `app` and on `try`: our bar and the widget.
pub(super) const STYLE: &str = concat!(include_str!("../whose.css"), include_str!("widget.css"));

/// The class of what the widget takes the place of. The script hides it, and only once the widget is there.
pub(super) const OLD: &str = "without-widget";

/// On `app`: the last wish that came to nothing and that somebody read about in this browser.
const READ_WISH_COOKIE: &str = "__Host-read-wish";

/// An address of ours on which somebody can press a button. A button of one doesn't count on another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    App,
    Try,
    Manage,
}

impl Place {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Try => "try",
            Self::Manage => "manage",
        }
    }
}

impl Frame {
    /// Closed and hidden. The script shows it as soon as it has an answer, so without one everything is as before.
    /// `point` is the address of the second frame, which only our page on `app` has.
    pub(super) fn widget(&self, point: Option<&str>) -> String {
        let point = point.map(|point| format!(" data-point=\"{}\"", escape(point)));
        let point = point.unwrap_or_default();
        format!(
            "<div class=\"wish-side\" data-app=\"{}\"{point} hidden>\
             <button type=\"button\" class=\"wish-button\" aria-haspopup=\"dialog\"><span></span></button>\
             <div class=\"wish-panel\" role=\"dialog\" aria-labelledby=\"wish-title\" hidden>\
             <button type=\"button\" class=\"wish-close\" aria-label=\"Close\">✕</button></div>\
             <p class=\"wish-says\"></p></div>",
            escape(&self.app_address())
        )
    }

    /// Our thin bar on `try`, in place of the yellow one when the widget is there.
    pub(super) fn trial_bar(&self, session: &Session, words: &WishWords) -> String {
        format!(
            "<header class=\"bar ours with-widget\"><p class=\"whose\">You are trying: <bdi>{}</bdi></p>\
             <nav aria-label=\"Our links\"><a href=\"/\">Open again</a><a href=\"{}\">Back to my app</a>\
             <p>You are <strong>{}</strong></p></nav></header>",
            escape(&short(words.as_str())),
            escape(&self.app_address()),
            escape(self.name_of(&session.person)),
        )
    }

    /// Who asks for something in the widget. `Err` is a page without a piece of it, so the script keeps what somebody has
    /// typed. It leads nowhere: only a whole page can go and get a session.
    pub async fn widget_session(&self, request: &Request<Vec<u8>>, place: Place) -> Or<Session> {
        if !address(request).is_ok_and(|host| self.is_at(host, place.label())) {
            return Err(self.nothing_here());
        }
        let key = cookie(request.headers(), SESSION_COOKIE);
        let (title, why) = SIGNED_OUT;
        let session = self.known(key).await?;
        session.ok_or_else(|| self.says(StatusCode::FORBIDDEN, title, why))
    }

    /// What stands in the frame beside the panel. `label` is the first one of its address. `None`: a view that isn't of this
    /// session, or that we don't know.
    pub fn in_frame(&self, session: &Session, label: &str) -> Option<InFrame> {
        FormId::new(label).ok()?;
        let router = &self.outside.router;
        router.in_frame(&session.key, &self.host(label))
    }

    /// Whether there is a page in that frame that we can ask for once more. That goes only for a view of this session.
    pub fn has_page(&self, session: &Session, label: &str) -> bool {
        self.outside
            .router
            .has_page(&session.key, &self.host(label))
    }

    pub async fn page_again(&self, session: &Session, label: &str) -> Result<Vec<u8>, NoPage> {
        let router = &self.outside.router;
        router.page_again(&session.key, &self.host(label)).await
    }

    /// The hidden field of a form on this address, as `deed_field` makes it for `manage`.
    pub fn deed_field_at(&self, place: Place, session: &Session, deed: &str) -> String {
        hidden(&deed_form(session, place, deed))
    }

    /// `is_deed` for a form on this address. It has to come from a page on the same one.
    pub fn is_deed_at(
        &self,
        place: Place,
        request: &Request<Vec<u8>>,
        session: &Session,
        deed: &str,
    ) -> Or<()> {
        if self.is_our_form(request, place.label(), &deed_form(session, place, deed)) {
            Ok(())
        } else {
            Err(self.wrong_form())
        }
    }

    /// `is_from_manage` for this address, with the same limits.
    pub fn is_from(&self, request: &Request<Vec<u8>>, place: Place) -> bool {
        self.is_form_from(request, place.label())
    }

    /// `piece` is markup. Nobody but our own page can read or show it.
    pub fn widget_answer(&self, says: Says, piece: String) -> Answer {
        let mut answer = Response::new(piece.into_bytes());
        *answer.status_mut() = says.status();
        let kind = HeaderValue::from_static("text/html; charset=utf-8");
        answer.headers_mut().insert("content-type", kind);
        let policy =
            "default-src 'none'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";
        protect(answer, policy)
    }

    /// Whether somebody has read in this browser what became of this wish.
    pub fn was_read(&self, headers: &HeaderMap, person: &PersonId, wish: &VersionId) -> bool {
        cookie(headers, READ_WISH_COOKIE) == Some(read(person, wish).as_str())
    }

    pub fn remember_read(&self, answer: &mut Answer, person: &PersonId, wish: &VersionId) {
        set_cookie(
            answer,
            READ_WISH_COOKIE,
            &read(person, wish),
            Some(REMEMBERED),
        );
    }
}

/// A hash, so whoever reads the cookies of a computer finds neither a name nor a wish in them.
fn read(person: &PersonId, wish: &VersionId) -> String {
    Hash::of(format!("read {person} {wish}").as_bytes()).to_string()
}
