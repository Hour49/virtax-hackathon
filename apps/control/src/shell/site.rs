//! What answers requests, and which site a public address belongs to.

use super::settings::dns_name;
use http::request::Parts;
use http::{HeaderMap, HeaderValue, Request, Response, StatusCode, Uri};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// A part that answers whole requests. The listener has read the body, within the limits. If the
/// caller goes away, the future is dropped.
pub trait Site: Send + Sync {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a>;

    /// Asked before the body is read. An answer here ends the request, and nobody reads the rest.
    fn before_the_body(&self, _head: &Parts) -> Option<Response<Vec<u8>>> {
        None
    }

    /// What the caller gets when `answer` could not give anything.
    fn in_place_of_an_answer(&self, _head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        let mut answer = empty(why.status());
        answer
            .headers_mut()
            .insert("connection", HeaderValue::from_static("close"));
        answer
    }
}

/// Why `Site::answer` was not asked, or gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoAnswer {
    #[error("request body too large")]
    TooLarge,
    #[error("request body timed out")]
    TooSlow,
    #[error("request body malformed")]
    Malformed,
    #[error("the site panicked")]
    Panicked,
}

impl NoAnswer {
    pub(crate) fn status(self) -> StatusCode {
        match self {
            Self::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::TooSlow => StatusCode::REQUEST_TIMEOUT,
            Self::Malformed => StatusCode::BAD_REQUEST,
            Self::Panicked => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

pub type Answered<'a> = Pin<Box<dyn Future<Output = Response<Vec<u8>>> + Send + 'a>>;

/// The four kinds of address of spec 03.
#[derive(Clone)]
pub struct Sites {
    pub app: Arc<dyn Site>,
    pub trial: Arc<dyn Site>,
    pub manage: Arc<dyn Site>,
    /// Every other label directly under the host: the router knows which of them exist.
    pub views: Arc<dyn Site>,
}

/// Everything behind the public address. It chooses the site by the host alone. A request without
/// exactly one host that is ours gets a 404 with an empty body, and no site sees it.
pub struct Public {
    host: String,
    sites: Sites,
}

impl Public {
    pub fn new(host: &str, sites: Sites) -> Self {
        Self {
            host: host.to_ascii_lowercase(),
            sites,
        }
    }
}

impl Site for Public {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            match self.site(request.headers(), request.uri()) {
                Some(site) => site.answer(request).await,
                None => empty(StatusCode::NOT_FOUND),
            }
        })
    }

    fn before_the_body(&self, head: &Parts) -> Option<Response<Vec<u8>>> {
        match self.site(&head.headers, &head.uri) {
            Some(site) => site.before_the_body(head),
            None => Some(empty(StatusCode::NOT_FOUND)),
        }
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        match self.site(&head.headers, &head.uri) {
            Some(site) => site.in_place_of_an_answer(head, why),
            None => empty(StatusCode::NOT_FOUND),
        }
    }
}

impl Public {
    fn site(&self, headers: &HeaderMap, target: &Uri) -> Option<&dyn Site> {
        let site = match self.label(headers, target)?.as_str() {
            "app" => &self.sites.app,
            "try" => &self.sites.trial,
            "manage" => &self.sites.manage,
            _ => &self.sites.views,
        };
        Some(site.as_ref())
    }

    fn label(&self, headers: &HeaderMap, target: &Uri) -> Option<String> {
        let mut hosts = headers.get_all(http::header::HOST).iter();
        let host = hosts.next()?.to_str().ok()?;
        if hosts.next().is_some() {
            return None;
        }
        let authority = host.parse::<http::uri::Authority>().ok()?;
        if host.contains('@') || (host.contains(':') && authority.port_u16().is_none()) {
            return None;
        }
        if target
            .authority()
            .is_some_and(|target| !target.as_str().eq_ignore_ascii_case(host))
        {
            return None;
        }
        let hostname = authority.host().to_ascii_lowercase();
        if !dns_name(&hostname) {
            return None;
        }
        // Without a label, as somebody types it who doesn't know better. `app` shows the way.
        if hostname == self.host {
            return Some("app".to_owned());
        }
        let (label, suffix) = hostname.split_once('.')?;
        (suffix == self.host).then(|| label.to_owned())
    }
}

pub(crate) fn empty(status: StatusCode) -> Response<Vec<u8>> {
    let mut answer = Response::new(Vec::new());
    *answer.status_mut() = status;
    answer
}
