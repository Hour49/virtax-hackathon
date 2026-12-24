//! Bounded, process-local views. A cookie authenticates exactly one immutable view binding.

use super::headers;
use super::routing::Binding;
use super::{Router, Show, View, ViewError};
use http::{HeaderMap, Request};
use std::collections::BTreeMap;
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
    grant: Grant,
    until: Time,
    code: Option<Secret<String>>,
    code_until: Time,
    cookie: Secret<String>,
    forms: BTreeMap<FormId, Time>,
}

#[derive(Default)]
pub(super) struct Views(BTreeMap<String, Record>);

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
    #[error("the view has no room for more forms")]
    Full,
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
            grant,
            until: route.session.until,
            code: Some(code),
            code_until: now.plus(self.settings.code_life.as_secs()),
            cookie: Secret::new(random()),
            forms: BTreeMap::new(),
        };
        let mut views = self.views();
        views.0.retain(|_, record| now < record.until);
        let for_session = views
            .0
            .values()
            .filter(|record| record.grant.session.expose() == key.expose())
            .count();
        if views.0.len() >= MAX_VIEWS
            || for_session >= MAX_SESSION_VIEWS
            || views.0.contains_key(&address)
        {
            return Err(ViewError::Store(StoreError::Failed {
                why: "view capacity exhausted or random ID repeated".into(),
            }));
        }
        views.0.insert(address.clone(), record);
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
        let record = views.0.get_mut(address).ok_or(ViewRefused::Credential)?;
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
            let cookie = cookie(request.headers())?;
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
            .0
            .get_mut(&grant.address)
            .ok_or(ViewRefused::Credential)?;
        record.forms.retain(|_, until| now < *until);
        if record.forms.len() >= MAX_FORMS {
            return Err(ViewRefused::Full);
        }
        let form = FormId::random(self.outside.ids.as_ref());
        if record.forms.contains_key(&form) {
            return Err(ViewRefused::Full);
        }
        record
            .forms
            .insert(form.clone(), now.plus(self.settings.form_life.as_secs()));
        Ok(form)
    }

    pub(super) fn knows_form(&self, grant: &Grant, form: &FormId) -> bool {
        let views = self.views();
        views
            .0
            .get(&grant.address)
            .and_then(|record| record.forms.get(form))
            .is_some_and(|until| self.outside.clock.now() < *until)
    }
}

fn cookie(headers: &HeaderMap) -> Result<&str, ViewRefused> {
    let mut found = None;
    for header in headers.get_all("cookie") {
        let text = header.to_str().map_err(|_| ViewRefused::Credential)?;
        for pair in text.split(';') {
            if let Some((COOKIE, value)) = pair.trim().split_once('=') {
                if found.is_some() {
                    return Err(ViewRefused::Credential);
                }
                found = Some(value);
            }
        }
    }
    found.ok_or(ViewRefused::Credential)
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
            assert!(cookie(&headers).is_err());
        }
        let mut headers = HeaderMap::new();
        headers.insert("cookie", "theme=dark; __Host-view=x; z=1".parse().unwrap());
        assert_eq!(cookie(&headers).unwrap(), "x");
    }
}
