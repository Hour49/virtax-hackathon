//! What all pages on `manage` share (spec 03, "Pages on `manage`"). `Frame::session` says who asks.

use super::answers::see;
use super::{Answer, Frame, Or};
use http::{Request, Response, StatusCode};
use std::fmt::Display;
use std::num::NonZeroU8;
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
    pub fn manage_page(&self, _page: &ManagePage<'_>) -> Answer {
        not_built()
    }

    /// The hidden field that each form on `manage` needs, as markup. `deed` names what the button does and
    /// what it is about, such as `yes <version>`. So a button on an old page can't act on something newer.
    ///
    /// Its value follows from the session key and the deed, and gives neither away. Nothing is stored.
    pub fn deed_field(&self, _session: &Session, _deed: &str) -> String {
        String::new()
    }

    /// Is this our own form for exactly this deed? It has to come from a page on `manage`, as a form, and
    /// with the field that this session got. `Err` is the answer to give (403): nothing was changed.
    ///
    /// Ask it before anything is changed. The method and the path are for the caller to look at.
    pub fn is_deed(&self, _request: &Request<Vec<u8>>, _session: &Session, _deed: &str) -> Or<()> {
        Err(Box::new(not_built()))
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
        *self.failed(error)
    }
}

fn not_built() -> Answer {
    let mut answer = Response::new(Vec::new());
    *answer.status_mut() = StatusCode::NOT_IMPLEMENTED;
    answer
}
