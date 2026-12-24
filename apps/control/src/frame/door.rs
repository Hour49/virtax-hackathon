//! The address without a label, `localhost:8080` say (spec 03, "Addresses"). Everybody types it first.

use super::answers::Page;
use super::html::escape;
use super::{Answer, Frame, Or};
use http::{Method, Request, StatusCode};

impl Frame {
    /// A sign and no part of the app: it knows nobody, and there is nothing else at this name. The link
    /// comes from the settings.
    pub(super) fn door(&self, request: &Request<Vec<u8>>) -> Or<Answer> {
        if (request.method(), request.uri().path()) != (&Method::GET, "/") {
            return Err(self.nothing_here());
        }
        let body = format!(
            "<main><h1>The app is one step further</h1>\
             <p>This address only shows the way.</p>\
             <p><a class=\"button main\" href=\"{}\">Open the app</a></p></main>",
            escape(&self.app_address())
        );
        Ok(self.page(&Page {
            status: StatusCode::OK,
            title: "The way to the app",
            body,
            frames: None,
        }))
    }
}
