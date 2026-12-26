//! "Back" in the browser. It loads our page anew, which has a new random address for the app, but it gives the frame the address that
//! it had before. If our policy didn't name that one too, the frame would stay empty (`evidence/browser/back.js`).
//!
//! The browser keeps the list itself, in a cookie. The router's memory would not do: after a restart, or when somebody else has signed
//! in, a page of ours has to stand in the frame and say so.

use super::answers::set_cookie;
use super::news::REMEMBERED;
use super::{Answer, Frame};
use crate::router::{Show, View, cookie};
use http::HeaderMap;
use yours_core::ids::FormId;

/// So many addresses that a frame had before are named (starting value).
const MOST: usize = 8;

/// Each page of ours has its own list, so no version can move its frame to the normal app or to a trial. `try` is a host of its own.
fn list(show: Show) -> &'static str {
    match show {
        Show::Current | Show::Trial => "__Host-frames",
        Show::NormalApp => "__Host-normal-frames",
    }
}

impl Frame {
    /// The labels of the addresses that this page of ours gave its frame in this browser before, the newest first. Whatever the cookie
    /// says, only whole random names count. The caller puts our own host behind each.
    pub(super) fn earlier<'a>(&self, headers: &'a HeaderMap, show: Show) -> Vec<&'a str> {
        let labels = cookie(headers, list(show)).unwrap_or_default().split('.');
        labels
            .filter(|label| FormId::new(*label).is_ok())
            // Each "back" makes one more that its frame never asks for. They would push out the right one.
            .filter(|label| !self.outside.router.nobody_asked_for(&self.host(label)))
            .take(MOST)
            .collect()
    }
}

/// They are no secret: nobody gets in without the code or the cookie of the view.
pub(super) fn remember(answer: &mut Answer, view: &View, earlier: &[&str]) {
    let new = view.address.split('.').next().unwrap_or_default();
    let labels = [&[new], earlier].concat().join(".");
    set_cookie(answer, list(view.show), &labels, Some(REMEMBERED));
}
