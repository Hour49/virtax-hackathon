//! What everybody gets while the program starts. The first start makes machines and takes minutes.

use super::Answer;
use super::answers::{Page, page};
use crate::shell::site::{Answered, Site};
use http::request::Parts;
use http::{HeaderValue, Request, StatusCode};
use std::sync::Arc;
use yours_core::ids::FormId;
use yours_core::ports::system::Ids;

/// A page that asks again by itself. It stands in for all our sites.
pub struct Starting {
    pub ids: Arc<dyn Ids>,
}

/// How many seconds until the browser asks again.
const AGAIN: &str = "5";

impl Starting {
    fn page(&self) -> Answer {
        let nonce = FormId::random(self.ids.as_ref()).to_string();
        let mut answer = page(
            &nonce,
            &Page {
                status: StatusCode::SERVICE_UNAVAILABLE,
                title: "The app is starting",
                body: "<main><h1>The app is starting</h1>\
                       <p>The first time, this can take a few minutes. This page looks again by itself.</p></main>"
                    .to_owned(),
                frames: None,
            },
        );
        for name in ["refresh", "retry-after"] {
            let headers = answer.headers_mut();
            headers.insert(name, HeaderValue::from_static(AGAIN));
        }
        answer
    }
}

impl Site for Starting {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { self.page() })
    }

    /// Nothing that somebody sends now can be saved, so nobody reads it.
    fn before_the_body(&self, _: &Parts) -> Option<Answer> {
        Some(self.page())
    }
}
