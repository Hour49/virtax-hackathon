//! The page that somebody has open, asked for once more and only for us (spec 12, part 2). It goes the whole way of a page view,
//! so it can't save, and nobody else's view is ever asked.

use super::{OfTheApp, Visit};
use crate::router::{Router, headers};
use http::{Request, Response, StatusCode};
use yours_core::secret::Secret;

/// Why there is no page to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoPage {
    /// The last thing in the view was no page that somebody opened, but the answer to a form, for example. To ask for that once
    /// more would send the form again.
    NotOpen,
    /// It didn't come once more.
    Failed,
}

impl Router {
    /// Is there a page in this view of this session that we can ask for again?
    pub fn has_page(&self, key: &Secret<String>, address: &str) -> bool {
        self.last_page(key, address).is_some()
    }

    pub async fn page_again(&self, key: &Secret<String>, address: &str) -> Result<Vec<u8>, NoPage> {
        let (grant, path) = self.last_page(key, address).ok_or(NoPage::NotOpen)?;
        let request = Request::get(path).header("host", address).body(vec![]);
        let visit = Visit {
            grant,
            request: request.map_err(|_| NoPage::Failed)?,
            form: None,
            is_for_us: true,
        };
        let session = &visit.grant.session;
        let place = self.requests.enter(session, self.settings.session_requests);
        let Ok(_slot) = place else {
            return Err(NoPage::Failed);
        };
        let answer = self.admitted(&visit).await;
        if is_a_page(&answer) && answer.status() == StatusCode::OK {
            Ok(answer.into_body())
        } else {
            Err(NoPage::Failed)
        }
    }

    /// What stands in the frame now. A style file or a redirect is not what somebody opened, and the page before it stays.
    pub(super) fn remember_page(&self, visit: &Visit, answer: &Response<Vec<u8>>) {
        if visit.is_for_us || !headers::is_the_page(visit.request.headers()) {
            return;
        }
        let is_of_the_app = answer.extensions().get::<OfTheApp>().is_some();
        if is_of_the_app && !is_a_page(answer) {
            return;
        }
        let is_opened = is_of_the_app && visit.form.is_none() && answer.status() == StatusCode::OK;
        let path = visit.request.uri().path_and_query();
        let path = path
            .filter(|_| is_opened)
            .map(|path| path.as_str().to_owned());
        self.opened(&visit.grant, path);
    }
}

/// An answer of the app that a frame shows as a page.
fn is_a_page(answer: &Response<Vec<u8>>) -> bool {
    let kind = headers::single(answer.headers(), "content-type").unwrap_or_default();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    answer.extensions().get::<OfTheApp>().is_some()
        && !answer.status().is_redirection()
        && kind.eq_ignore_ascii_case("text/html")
}
