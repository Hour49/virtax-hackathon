//! Bounded, process-local views. A cookie authenticates exactly one immutable view binding.

use super::headers;
use super::routing::Binding;
use super::{Router, Show, View, ViewError};
use http::{HeaderMap, Request};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{MutexGuard, PoisonError};
use yours_core::ids::{FormId, PersonId};
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;
use yours_core::time::Time;

const MAX_VIEWS: usize = 4096;
const MAX_SESSION_VIEWS: usize = 32;
const MAX_FORMS: usize = 256;
pub(super) const COOKIE: &str = "__Host-view";
const ENTER: &str = "/_enter?code=";

#[derive(Clone)]
pub(super) struct Grant {
    pub address: String,
    pub session: Secret<String>,
    pub person: PersonId,
    pub show: Show,
    pub binding: Binding,
}

struct Record {
    /// Views count up, so the lowest number is the oldest.
    number: u64,
    grant: Grant,
    until: Time,
    code: Option<Secret<String>>,
    code_until: Time,
    cookie: Secret<String>,
    /// Oldest first. `None`: the view was pushed out by newer ones of its session.
    forms: Option<VecDeque<(FormId, Time)>>,
}

#[derive(Default)]
pub(super) struct Views {
    records: BTreeMap<String, Record>,
    next_number: u64,
}

pub(super) struct Authenticated {
    pub grant: Grant,
    pub entered: Option<Secret<String>>,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ViewRefused {
    #[error("the view or credential is unknown")]
    Credential,
    #[error("the request is invalid")]
    Request(#[from] headers::Invalid),
    #[error("the view has ended")]
    Over,
    #[error("the random form ID was repeated")]
    RepeatedId,
}

impl Views {
    /// In a full session the oldest view ends. Nobody pushes out a view of another session.
    fn insert(&mut self, mut record: Record, now: Time) -> Result<(), StoreError> {
        self.records.retain(|_, record| now < record.until);
        let address = record.grant.address.clone();
        let session = record.grant.session.clone();
        self.make_room(&session);
        if self.records.len() >= MAX_VIEWS || self.records.contains_key(&address) {
            return Err(StoreError::Failed {
                why: "view capacity exhausted or random ID repeated".into(),
            });
        }
        record.number = self.next_number;
        self.next_number += 1;
        self.records.insert(address, record);
        Ok(())
    }

    /// An ended view is kept for a while, so that its frame hears "moved" and not "refused". Those
    /// are limited for each session too: otherwise one person who reloads often enough would fill
    /// the store for everyone.
    fn make_room(&mut self, session: &Secret<String>) {
        if let Some(oldest) = self.oldest(session, false)
            && let Some(record) = self.records.get_mut(&oldest)
        {
            record.forms = None;
            record.code = None;
        }
        if let Some(oldest) = self.oldest(session, true) {
            self.records.remove(&oldest);
        }
    }

    /// The oldest view of this session among the open or the ended ones, if there is no room for
    /// one more.
    fn oldest(&self, session: &Secret<String>, ended: bool) -> Option<String> {
        let views: Vec<_> = self
            .records
            .values()
            .filter(|known| known.forms.is_none() == ended)
            .filter(|known| known.grant.session.expose() == session.expose())
            .collect();
        let most = MAX_SESSION_VIEWS - usize::from(!ended);
        let oldest = views.iter().min_by_key(|known| known.number)?;
        (views.len() > most).then(|| oldest.grant.address.clone())
    }
}

impl Router {
    fn views(&self) -> MutexGuard<'_, Views> {
        self.views.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// For our outer page, which already knows the session. Creating a view leases no machine.
    pub async fn view(&self, key: &Secret<String>, show: Show) -> Result<View, ViewError> {
        let route = self.route(key, show).await?;
        let random = || FormId::random(self.outside.ids.as_ref()).to_string();
        let address = format!("{}.{}", random(), self.settings.host);
        let code = Secret::new(random());
        let enter = Secret::new(format!("{ENTER}{}", code.expose()));
        let grant = Grant {
            address: address.clone(),
            session: key.clone(),
            person: route.session.person,
            show,
            binding: route.binding,
        };
        let now = self.outside.clock.now();
        let record = Record {
            number: 0,
            grant,
            until: route.session.until,
            code: Some(code),
            code_until: now.plus(self.settings.code_life.as_secs()),
            cookie: Secret::new(random()),
            forms: Some(VecDeque::new()),
        };
        self.views().insert(record, now)?;
        Ok(View {
            address,
            enter,
            notice: route.destination.notice,
        })
    }

    pub(super) fn authenticate(
        &self,
        request: &Request<Vec<u8>>,
    ) -> Result<Authenticated, ViewRefused> {
        let address = headers::address(request)?;
        let mut views = self.views();
        let record = views
            .records
            .get_mut(address)
            .ok_or(ViewRefused::Credential)?;
        let path = request
            .uri()
            .path_and_query()
            .ok_or(ViewRefused::Credential)?
            .as_str();
        let entered = if let Some(code) = path.strip_prefix(ENTER) {
            if request.method() != http::Method::GET
                || self.outside.clock.now() >= record.code_until
                || !record
                    .code
                    .as_ref()
                    .is_some_and(|known| known.expose() == code)
            {
                return Err(ViewRefused::Credential);
            }
            record.code = None;
            Some(record.cookie.clone())
        } else {
            let cookie = cookie(request.headers(), COOKIE).ok_or(ViewRefused::Credential)?;
            if cookie != record.cookie.expose() {
                return Err(ViewRefused::Credential);
            }
            None
        };
        Ok(Authenticated {
            grant: record.grant.clone(),
            entered,
        })
    }

    pub(super) fn issue_form(&self, grant: &Grant) -> Result<FormId, ViewRefused> {
        let now = self.outside.clock.now();
        let mut views = self.views();
        let record = views
            .records
            .get_mut(&grant.address)
            .ok_or(ViewRefused::Credential)?;
        let forms = record.forms.as_mut().ok_or(ViewRefused::Over)?;
        forms.retain(|(_, until)| now < *until);
        let form = FormId::random(self.outside.ids.as_ref());
        if forms.iter().any(|(known, _)| *known == form) {
            return Err(ViewRefused::RepeatedId);
        }
        if forms.len() >= MAX_FORMS {
            forms.pop_front();
        }
        forms.push_back((form.clone(), now.plus(self.settings.form_life.as_secs())));
        Ok(form)
    }

    pub(super) fn view_is_over(&self, grant: &Grant) -> bool {
        self.views()
            .records
            .get(&grant.address)
            .is_none_or(|record| record.forms.is_none())
    }

    pub(super) fn knows_form(&self, grant: &Grant, form: &FormId) -> bool {
        let views = self.views();
        views
            .records
            .get(&grant.address)
            .and_then(|record| record.forms.as_ref())
            .is_some_and(|forms| {
                forms
                    .iter()
                    .any(|(known, until)| known == form && self.outside.clock.now() < *until)
            })
    }
}

/// The value of this cookie of ours, if it is there once. A page of another view can set cookies for the whole host, with any bytes
/// in them, so what isn't ours is passed over and never refused.
pub(crate) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let pairs = headers.get_all("cookie").into_iter();
    let mut ours = pairs
        .flat_map(|header| header.as_bytes().split(|byte| *byte == b';'))
        .filter_map(|pair| {
            pair.trim_ascii()
                .strip_prefix(name.as_bytes())?
                .strip_prefix(b"=")
        });
    match (ours.next(), ours.next()) {
        (Some(value), None) => std::str::from_utf8(value).ok(),
        (Some(_), Some(_)) | (None, _) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookies_require_the_host_prefix_and_exactly_one_value() {
        for value in [
            "view=x",
            "__Host-view=x; __Host-view=x",
            "__Host-view=x; __Host-view=y",
        ] {
            let mut headers = HeaderMap::new();
            headers.insert("cookie", value.parse().unwrap());
            assert!(cookie(&headers, COOKIE).is_none());
        }
        let mut headers = HeaderMap::new();
        headers.insert("cookie", "theme=dark; __Host-view=x; z=1".parse().unwrap());
        assert_eq!(cookie(&headers, COOKIE), Some("x"));
    }
}
