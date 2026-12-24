//! How the shell reaches the router. The listener has read the whole request, within the limits.

use super::{OurPage, Router, Typed};
use crate::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{HeaderValue, Method, Request, Response};

impl Site for Router {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(Router::answer(self, request))
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        let page = match why {
            NoAnswer::TooLarge => OurPage::TooLarge,
            NoAnswer::TooSlow => OurPage::TooSlow,
            NoAnswer::Malformed => OurPage::Refused,
            // The app may have saved before our mistake, and the text is gone.
            NoAnswer::Panicked if head.method == Method::POST => OurPage::SaveUnknown {
                typed: Typed(Vec::new()),
            },
            NoAnswer::Panicked => OurPage::Failed {
                offers_normal_app: false,
                typed: None,
            },
        };
        let mut answer = self.protect(self.our_page(page), None);
        let close = HeaderValue::from_static("close");
        answer.headers_mut().insert("connection", close);
        answer
    }
}
