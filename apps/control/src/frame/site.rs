//! How the shell reaches our pages.

use super::Frame;
use crate::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{HeaderValue, Request, Response, StatusCode};

impl Site for Frame {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(Frame::answer(self, request))
    }

    fn in_place_of_an_answer(&self, _: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        let status = match why {
            NoAnswer::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            NoAnswer::TooSlow => StatusCode::REQUEST_TIMEOUT,
            NoAnswer::Malformed => StatusCode::BAD_REQUEST,
            NoAnswer::Panicked => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let text = "Please open the page again and try once more.";
        let mut answer = *self.says(status, "That did not work", text);
        let close = HeaderValue::from_static("close");
        answer.headers_mut().insert("connection", close);
        answer
    }
}
