//! What all pages on `manage` share (spec 03, "Pages on `manage`"). `Frame::session` says who asks.

use super::answers::{Page, see};
use super::{Answer, Frame, Or, Place};
use http::{HeaderValue, Request, StatusCode};
use std::fmt::Display;
use std::num::NonZeroU8;
use yours_core::ids::Hash;
use yours_core::ports::live::Session;

/// How a page is answered. A closed list, so that no page makes up a number of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    /// 200.
    Fine,
    /// 400: what somebody typed or sent does not fit.
    NotUnderstood,
    /// 404: there is no such wish, update or page.
    NotThere,
    /// 409: it is refused as things are now.
    NotPossible,
    /// 502: something of ours failed.
    Failed,
    /// 503: one moment, we are updating.
    NotNow,
}

impl Says {
    pub(super) fn status(self) -> StatusCode {
        match self {
            Self::Fine => StatusCode::OK,
            Self::NotUnderstood => StatusCode::BAD_REQUEST,
            Self::NotThere => StatusCode::NOT_FOUND,
            Self::NotPossible => StatusCode::CONFLICT,
            Self::Failed => StatusCode::BAD_GATEWAY,
            Self::NotNow => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

/// A page of ours on `manage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagePage<'a> {
    pub says: Says,
    /// Text. It is escaped here.
    pub title: &'a str,
    /// Markup. Every text in it that is not ours goes through `escape` before.
    pub body: String,
    /// The browser loads the same address again after so many seconds, without a script. Only for the
    /// answer to a `GET`. **A page with something to type or choose in never does it,** whatever is asked
    /// for here: it would lose what somebody has typed. Hidden fields and buttons are fine.
    pub again_after: Option<NonZeroU8>,
}

impl Frame {
    /// With the look and the policy of all our pages: no script, no frame, and not in a frame.
    pub fn manage_page(&self, page: &ManagePage<'_>) -> Answer {
        self.manage_page_with(page, "")
    }

    /// The same, and `style` comes after the style of all our pages. It is a part of our program, so nothing
    /// from outside can get into it. The policy lets no other style in.
    pub fn manage_page_with(&self, page: &ManagePage<'_>, style: &'static str) -> Answer {
        self.manage_page_around(page, style, &[])
    }

    /// The same, with frames that may show these addresses and no others. Each one is ours, with its scheme and
    /// without a path.
    pub fn manage_page_around(
        &self,
        page: &ManagePage<'_>,
        style: &'static str,
        frames: &[String],
    ) -> Answer {
        let frames = frames.join(" ");
        let it = Page {
            status: page.says.status(),
            title: page.title,
            body: page.body.clone(),
            frames: Some(frames.as_str()).filter(|frames| !frames.is_empty()),
            script: None,
        };
        let mut answer = self.page_with(&it, style);
        if let Some(seconds) = page.again_after.filter(|_| !can_be_filled_in(&page.body)) {
            let seconds = HeaderValue::from(u16::from(seconds.get()));
            answer.headers_mut().insert("refresh", seconds);
        }
        answer
    }

    /// The hidden field that each form on `manage` needs, as markup. `deed` names what the button does and
    /// what it is about, such as `yes <version>`. So a button on an old page can't act on something newer.
    ///
    /// Its value follows from the session key and the deed, and gives neither away. Nothing is stored.
    pub fn deed_field(&self, session: &Session, deed: &str) -> String {
        self.deed_field_at(Place::Manage, session, deed)
    }

    /// Is this our own form for exactly this deed? It has to come from a page on `manage`, as a form, and
    /// with the field that this session got. `Err` is the answer to give (403): nothing was changed.
    ///
    /// Ask it before anything is changed. The method and the path are for the caller to look at.
    pub fn is_deed(&self, request: &Request<Vec<u8>>, session: &Session, deed: &str) -> Or<()> {
        self.is_deed_at(Place::Manage, request, session, deed)
    }

    /// After a form that worked: 303 to a page on `manage`, so that a reload sends nothing twice. `path` is
    /// one of ours, in plain ASCII, and begins with `/`.
    pub fn manage_goes_to(&self, path: &str) -> Answer {
        see(path)
    }

    /// For an address that does not exist (404), and for whoever must not know that it does.
    pub fn manage_has_no_such_page(&self) -> Answer {
        *self.nothing_here()
    }

    /// Something of ours failed (502). The reason goes to the log, and nobody else sees it.
    pub fn manage_failed(&self, error: &dyn Display) -> Answer {
        let text = "Please open the page again in a moment. We don't know whether what you did last was done, so \
                    please look before you do it again.";
        *self.failed_and_says(error, text)
    }
}

/// It follows from the key that only this browser has, and doesn't give it away. The address is in it, so a form of one
/// is worth nothing on another.
pub(super) fn deed_form(session: &Session, place: Place, deed: &str) -> String {
    let (at, key) = (place.label(), session.key.expose());
    Hash::of(format!("deed at {at} {key} {deed}").as_bytes()).to_string()
}

/// `body` is our own markup, and text in it is escaped, so each `<` begins a tag. An `input` that isn't
/// plainly hidden counts as one to fill in.
fn can_be_filled_in(body: &str) -> bool {
    let body = body.to_ascii_lowercase();
    body.split('<').any(|tag| {
        let tag = tag.split('>').next().unwrap_or_default();
        let mut words = tag.split([' ', '\t', '\n', '\r', '\x0c', '/']);
        match words.next() {
            Some("textarea" | "select") => true,
            Some("input") => !words.any(|word| word == "type=\"hidden\""),
            _ => false,
        }
    })
}
