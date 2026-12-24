//! How the pages on `manage` and the app lead to each other (spec 03, "Pages on `manage`").

use super::html::escape;
use super::{Frame, SIGN_OUT};
use http::Request;
use yours_core::ports::live::Session;

impl Frame {
    /// "You are <name>", "My wishes", "Open my app" and "Sign out", as markup for the start of `body`, before
    /// `<main>`. Without the link to `path`, the page that they are on. Nothing in it can be filled in, so a page
    /// with it can still load itself again. Somebody who is not among the test people is shown by their ID.
    pub fn manage_bar(&self, session: &Session, path: &str) -> String {
        let wishes = if path == "/" {
            ""
        } else {
            "<a href=\"/\">My wishes</a>"
        };
        format!(
            "<header class=\"bar\"><p>You are <strong>{}</strong></p><nav aria-label=\"Our links\">{wishes}\
             <a href=\"{}\">Open my app</a>\
             <form method=\"post\" action=\"{SIGN_OUT}\">{}<button>Sign out</button></form></nav></header>",
            escape(self.name_of(&session.person)),
            escape(&self.app_address()),
            self.deed_field(session, SIGN_OUT)
        )
    }

    /// `https://app.<host>/`, for a link. With the scheme and the port of the settings. Not escaped.
    pub fn app_address(&self) -> String {
        format!("{}/", self.origin("app"))
    }

    /// `https://try.<host>/`, in the same way.
    pub fn try_address(&self) -> String {
        format!("{}/", self.origin("try"))
    }

    /// The first half of `is_deed`: this is a form, and it comes from a page on `manage`. It says nothing
    /// about the session or the deed, so it never allows a change. It is for showing somebody the text that
    /// they typed when `is_deed` refused: without it, another page could put words into ours.
    pub fn is_from_manage(&self, request: &Request<Vec<u8>>) -> bool {
        self.is_form_from(request, "manage")
    }
}
