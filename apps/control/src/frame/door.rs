//! The address without a label, `localhost:8080` say (spec 03, "Addresses"). Everybody types it first.

use super::answers::Page;
use super::html::{escape, name};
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
            "<main>{}<h1>{} that everybody can change for themselves: write a wish, try what comes out, \
             and keep it if you like it.</h1>\
             <p><a class=\"button main\" href=\"{}\">Open Wishtree</a></p></main>",
            name(),
            if self.is_school() {
                "A school app"
            } else {
                "An app"
            },
            escape(&self.app_address())
        );
        Ok(self.page(&Page {
            status: StatusCode::OK,
            title: "Welcome",
            body,
            frames: None,
            script: None,
        }))
    }
}
