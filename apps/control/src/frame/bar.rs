//! How the pages on `manage` and the app lead to each other (spec 03, "Pages on `manage`").

use super::Frame;
use http::Request;
use yours_core::ports::live::Session;

impl Frame {
    /// "You are <name>", "My wishes" and "Open my app", as markup for the start of `body`, before `<main>`.
    /// Without the link to `path`, the page that they are on. It has no form, so a page with it can still
    /// load itself again. Somebody who is not among the test people is shown by their ID.
    pub fn manage_bar(&self, _session: &Session, _path: &str) -> String {
        String::new()
    }

    /// `https://app.<host>/`, for a link. With the scheme and the port of the settings. Not escaped.
    pub fn app_address(&self) -> String {
        String::new()
    }

    /// `https://try.<host>/`, in the same way.
    pub fn try_address(&self) -> String {
        String::new()
    }

    /// The first half of `is_deed`: this is a form, and it comes from a page on `manage`. It says nothing
    /// about the session or the deed, so it never allows a change. It is for showing somebody the text that
    /// they typed when `is_deed` refused: without it, another page could put words into ours.
    pub fn is_from_manage(&self, _request: &Request<Vec<u8>>) -> bool {
        false
    }
}
