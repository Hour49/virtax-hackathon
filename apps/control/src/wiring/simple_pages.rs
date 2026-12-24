//! Our own pages, as simple as they can be: a frame around the app, and a sentence in place of it.
//! W1-16 (#35) replaces this file with sign-in, the trial bar and pages that open a new view alone.

use crate::router::{GivenBack, OurPage, OurPages, Router, Show, Typed, View, ViewError, cookie};
use crate::shell::site::{Answered, Site, empty};
use http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode};
use std::fmt::Write;
use std::sync::Arc;
use yours_core::secret::Secret;

/// It holds the key of a `Session`. Sign-in will set it.
pub const SESSION_COOKIE: &str = "__Host-session";

/// The page on `app.` or `try.`: one closed frame with a new view.
pub struct OuterPage {
    pub router: Arc<Router>,
    pub show: Show,
}

impl Site for OuterPage {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            if request.method() != Method::GET || request.uri().path() != "/" {
                return empty(StatusCode::NOT_FOUND);
            }
            self.page(request.headers()).await
        })
    }
}

impl OuterPage {
    async fn page(&self, headers: &HeaderMap) -> Response<Vec<u8>> {
        let Some(key) = cookie(headers, SESSION_COOKIE) else {
            return sentence(StatusCode::OK, "You are not signed in.");
        };
        match self
            .router
            .view(&Secret::new(key.to_owned()), self.show)
            .await
        {
            Ok(view) => self.frame(&view),
            Err(ViewError::NoSession) => sentence(StatusCode::OK, "You are not signed in."),
            Err(ViewError::NoTrial) => sentence(StatusCode::OK, "You are not trying a version."),
            Err(error @ (ViewError::Store(_) | ViewError::Ledger(_))) => {
                tracing::error!(%error, "no view for this page");
                let text = "Something went wrong on our side. Please try again.";
                sentence(StatusCode::SERVICE_UNAVAILABLE, text)
            }
        }
    }

    fn frame(&self, view: &View) -> Response<Vec<u8>> {
        let origin = format!("{}://{}", self.router.settings().scheme, view.address);
        let frame = format!(
            "<iframe title=\"The app\" sandbox=\"allow-scripts allow-forms allow-same-origin\" \
             src=\"{}{}\"></iframe>",
            escape(&origin),
            escape(view.enter.expose())
        );
        protected(StatusCode::OK, &frame, &origin)
    }
}

fn sentence(status: StatusCode, text: &str) -> Response<Vec<u8>> {
    protected(status, &format!("<p>{}</p>", escape(text)), "'none'")
}

/// `frames` is the only address that a frame of this page may show.
fn protected(status: StatusCode, body: &str, frames: &str) -> Response<Vec<u8>> {
    let mut answer = Response::new(document(body));
    *answer.status_mut() = status;
    let policy = format!(
        "default-src 'none'; frame-src {frames}; frame-ancestors 'none'; base-uri 'none'; \
         form-action 'none'"
    );
    let policy = HeaderValue::from_str(&policy).unwrap_or(HeaderValue::from_static(
        "default-src 'none'; frame-ancestors 'none'",
    ));
    let headers = answer.headers_mut();
    headers.insert("content-security-policy", policy);
    for (name, value) in [
        ("content-type", "text/html; charset=utf-8"),
        // The address of the frame has a code in it that works once.
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    answer
}

fn document(body: &str) -> Vec<u8> {
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Yours</title>{body}</html>"
    )
    .into_bytes()
}

/// Our sentences inside the frame, in place of the app.
pub struct SimplePages;

impl OurPages for SimplePages {
    fn html(&self, page: &OurPage) -> Vec<u8> {
        let (text, typed) = match page {
            OurPage::Refused => ("This page can't be shown here.", None),
            OurPage::TooLarge => (
                "That was too large, and nothing was saved. If you go back, your browser usually still \
                 has what you typed.",
                None,
            ),
            OurPage::TooSlow => (
                "That took too long to arrive, and nothing was saved. If you go back, your browser \
                 usually still has what you typed.",
                None,
            ),
            OurPage::Moved => ("The app has changed. Please load the page again.", None),
            OurPage::Starting { typed } => (
                "The app is starting. Please try again in a moment.",
                typed.as_ref(),
            ),
            OurPage::Updating { typed } => ("One moment, we are updating.", typed.as_ref()),
            OurPage::Failed { typed, .. } => ("This page of the app doesn't work.", typed.as_ref()),
            OurPage::SaveUnknown { typed } => (
                "We don't know whether this was saved. Please look before you send it again.",
                Some(typed),
            ),
            OurPage::GivenBack { why, typed } => (
                match why {
                    GivenBack::AppUpdated => {
                        "The app was updated, please check and send again. Nothing was sent."
                    }
                    GivenBack::FormOver => {
                        "This form is too old. Nothing was sent. Please open the page again."
                    }
                },
                Some(typed),
            ),
        };
        let mut body = format!("<p>{}</p>", escape(text));
        for (name, value) in typed.map(|Typed(fields)| fields).into_iter().flatten() {
            // Writing to a `String` cannot fail.
            let _ = write!(body, "<p>{}</p><pre>{}</pre>", escape(name), escape(value));
        }
        document(&body)
    }
}

/// For text and for values in double quotes.
fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            c => safe.push(c),
        }
    }
    safe
}
