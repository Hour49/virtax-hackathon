//! What answers requests, and which site a public address belongs to.

use super::NOT_BUILT;
use http::{Request, Response, StatusCode};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// A part that answers whole requests. The listener has read the body, within the limits. If the
/// caller goes away, the future is dropped.
pub trait Site: Send + Sync {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a>;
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
    _host: String,
    _sites: Sites,
}

impl Public {
    pub fn new(host: &str, sites: Sites) -> Self {
        Self {
            _host: host.to_owned(),
            _sites: sites,
        }
    }
}

impl Site for Public {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { not_built() })
    }
}

pub(crate) fn not_built() -> Response<Vec<u8>> {
    let mut answer = Response::new(NOT_BUILT.into());
    *answer.status_mut() = StatusCode::NOT_IMPLEMENTED;
    answer
}
