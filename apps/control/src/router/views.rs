//! Bounded, process-local views. A cookie authenticates exactly one immutable view binding.

mod pointing;

use super::forms::{Issued, RepeatedId};
use super::headers;
use super::routing::Binding;
use super::{InFrame, Router, Show, View, ViewError};
use http::{HeaderMap, Request};
pub use pointing::PointedAt;
use pointing::Pointing;
use std::collections::BTreeMap;
use std::sync::{MutexGuard, PoisonError};
use yours_core::ids::{FormId, PersonId};
use yours_core::ports::live::StoreError;
use yours_core::secret::Secret;
use yours_core::time::Time;

const MAX_VIEWS: usize = 4096;
/// Open ones, and as many ended ones, over all sessions of a person.
const MAX_PERSON_VIEWS: usize = 32;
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
    /// `None`: the view is over. Newer ones of its person have pushed it out, or our page with another session has ended it.
    forms: Option<Issued>,
    /// Our page about slow data has loaded itself again, and no page of the app was shown since.
    has_loaded_again: bool,
    /// A page of the app was shown.
    has_shown: bool,
    /// A browser has asked for this address, whatever the answer was. So "back" can bring it here.
    was_asked_for: bool,
    /// The path of the page in the frame, if somebody opened it and it can be asked for again.
    page: Option<String>,
    /// The address of the second frame of the same page of ours.
    second: Option<String>,
    pointing: Option<Pointing>,
}

impl Record {
    fn is_open_for(&self, session: &Secret<String>, now: Time) -> bool {
        self.forms.is_some() && now < self.until && self.grant.session.expose() == session.expose()
    }
}

#[derive(Default)]
pub(super) struct Views {
    records: BTreeMap<String, Record>,
    next_number: u64,
}

pub(super) struct Authenticated {
    pub grant: Grant,
    /// The request came with the right code for this address. `use_code` turns it into the cookie.
    pub code: Option<Secret<String>>,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ViewRefused {
    #[error("the view or credential is unknown")]
    Credential,
    #[error("the request is invalid")]
    Request(#[from] headers::Invalid),
    #[error("the view has ended")]
    Over,
    #[error(transparent)]
    RepeatedId(#[from] RepeatedId),
}

impl Views {
    /// Signing in again gives nobody more views, so one person fills only their own part. If the store is
    /// full all the same, the oldest views go, whoever has them: a new visitor is never locked out.
    fn insert(&mut self, mut record: Record, now: Time) -> Result<(), StoreError> {
        self.records.retain(|_, record| now < record.until);
        self.forget(now);
        let address = record.grant.address.clone();
        self.make_room(&record.grant.person);
        if self.records.len() >= MAX_VIEWS
            && let Some(oldest) = self.oldest(true, |_| true).or(self.oldest(false, |_| true))
        {
            self.records.remove(&oldest);
        }
        if self.records.contains_key(&address) {
            return Err(StoreError::Failed {
                why: "random ID repeated".into(),
            });
        }
        record.number = self.next_number;
        self.next_number += 1;
        self.records.insert(address, record);
        Ok(())
    }

    /// An ended view is kept for a while, so that its frame hears "moved" and not "refused". Those are
    /// limited for each person too.
    fn make_room(&mut self, person: &PersonId) {
        let is_theirs = |record: &Record| record.grant.person == *person;
        let count = |views: &Self, ended: bool| {
            let views = views.records.values().filter(|view| is_theirs(view));
            views.filter(|view| view.forms.is_none() == ended).count()
        };
        if count(self, false) >= MAX_PERSON_VIEWS
            && let Some(oldest) = self.oldest(false, is_theirs)
            && let Some(record) = self.records.get_mut(&oldest)
        {
            record.forms = None;
            record.code = None;
        }
        if count(self, true) > MAX_PERSON_VIEWS
            && let Some(oldest) = self.oldest(true, is_theirs)
        {
            self.records.remove(&oldest);
        }
    }

    /// The oldest one among the open or the ended views that fit.
    fn oldest(&self, ended: bool, fits: impl Fn(&Record) -> bool) -> Option<String> {
        let views = self.records.values();
        views
            .filter(|known| known.forms.is_none() == ended && fits(known))
            .min_by_key(|known| known.number)
            .map(|oldest| oldest.grant.address.clone())
    }
}

impl Router {
    fn views(&self) -> MutexGuard<'_, Views> {
        self.views.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// For our outer page, which already knows the session. Creating a view leases no machine.
    pub async fn view(&self, key: &Secret<String>, show: Show) -> Result<View, ViewError> {
        let route = self.route(key, show).await?;
        let notice = self.notice(&route, show).await?;
        let release = route.binding.release.clone();
        let address = self.random_address();
        let code = self.random();
        let enter = Secret::new(format!("{ENTER}{}", code.expose()));
        let (words, author) = route.wish.map(|wish| (wish.words, wish.author)).unzip();
        let made_by = author.filter(|author| *author != route.session.person);
        let grant = Grant {
            address: address.clone(),
            session: key.clone(),
            person: route.session.person,
            show,
            binding: route.binding,
        };
        let now = self.outside.clock.now();
        let second = (show != Show::Trial).then(|| self.random_address());
        let record = Record {
            number: 0,
            grant,
            until: route.session.until,
            code: Some(code),
            code_until: now.plus(self.settings.code_life.as_secs()),
            cookie: self.random(),
            forms: Some(Issued::default()),
            has_loaded_again: false,
            has_shown: false,
            was_asked_for: false,
            page: None,
            second: second.clone(),
            pointing: None,
        };
        self.views().insert(record, now)?;
        Ok(View {
            address,
            show,
            enter,
            notice,
            words,
            made_by,
            release,
            point: second,
        })
    }

    fn random(&self) -> Secret<String> {
        Secret::new(FormId::random(self.outside.ids.as_ref()).to_string())
    }

    fn random_address(&self) -> String {
        format!("{}.{}", self.random().expose(), self.settings.host)
    }

    /// `None`: this address is no open view of this session. After a restart we know none.
    pub fn in_frame(&self, key: &Secret<String>, address: &str) -> Option<InFrame> {
        let views = self.views();
        let record = views.records.get(address)?;
        let grant = &record.grant;
        let is_theirs = record.is_open_for(key, self.outside.clock.now());
        is_theirs.then(|| InFrame {
            show: grant.show,
            version: grant.binding.version.clone(),
            displayed: grant.binding.displayed.clone(),
            has_shown: record.has_shown,
        })
    }

    pub(super) fn authenticate(
        &self,
        request: &Request<Vec<u8>>,
    ) -> Result<Authenticated, ViewRefused> {
        let address = headers::address(request)?;
        let mut views = self.views();
        let record = views.records.get_mut(address);
        let record = record.ok_or(ViewRefused::Credential)?;
        record.was_asked_for = true;
        let path = request
            .uri()
            .path_and_query()
            .ok_or(ViewRefused::Credential)?
            .as_str();
        let code = if let Some(code) = path.strip_prefix(ENTER) {
            if request.method() != http::Method::GET
                || self.outside.clock.now() >= record.code_until
                || !record
                    .code
                    .as_ref()
                    .is_some_and(|known| known.expose() == code)
            {
                return Err(ViewRefused::Credential);
            }
            record.code.clone()
        } else {
            let cookie = cookie(request.headers(), COOKIE).ok_or(ViewRefused::Credential)?;
            if cookie != record.cookie.expose() {
                return Err(ViewRefused::Credential);
            }
            None
        };
        Ok(Authenticated {
            grant: record.grant.clone(),
            code,
        })
    }

    /// Can "back" lead from our page with the view `now` to this address, which the same browser had before? Not if its frame has never
    /// asked for it: each "back" makes one of those, and they would push out the right one. Yes if we don't know it, for example after a
    /// restart.
    ///
    /// A view of another session ends here. If two people are chosen in two tabs at the same moment, both sessions run, and the app of
    /// one of them must not stand below the name of the other.
    pub fn back_leads_to(&self, address: &str, now: &str) -> bool {
        let mut views = self.views();
        let session = views.records.get(now).map(|now| now.grant.session.clone());
        let Some(before) = views.records.get_mut(address) else {
            return true;
        };
        if session.is_none_or(|now| now.expose() != before.grant.session.expose()) {
            (before.forms, before.code) = (None, None);
        }
        before.was_asked_for
    }

    /// The cookie of the view, once.
    pub(super) fn use_code(&self, grant: &Grant, code: &Secret<String>) -> Option<Secret<String>> {
        let mut views = self.views();
        let record = views.records.get_mut(&grant.address)?;
        record
            .code
            .take_if(|known| known.expose() == code.expose())?;
        Some(record.cookie.clone())
    }

    pub(super) fn issue_form(&self, grant: &Grant) -> Result<FormId, ViewRefused> {
        let now = self.outside.clock.now();
        let mut views = self.views();
        let record = views
            .records
            .get_mut(&grant.address)
            .ok_or(ViewRefused::Credential)?;
        let forms = record.forms.as_mut().ok_or(ViewRefused::Over)?;
        Ok(forms.issue(self.outside.ids.as_ref(), now, self.settings.form_life)?)
    }

    /// May our page about slow data load itself again? Once, until the view shows a page of the app.
    pub(super) fn may_load_again(&self, grant: &Grant) -> bool {
        let mut views = self.views();
        let record = views.records.get_mut(&grant.address);
        record.is_some_and(|record| !std::mem::replace(&mut record.has_loaded_again, true))
    }

    pub(super) fn shows_the_app(&self, grant: &Grant) {
        if let Some(record) = self.views().records.get_mut(&grant.address) {
            record.has_loaded_again = false;
            record.has_shown = true;
        }
    }

    pub(super) fn last_page(&self, key: &Secret<String>, address: &str) -> Option<(Grant, String)> {
        let now = self.outside.clock.now();
        let views = self.views();
        let record = views.records.get(address)?;
        let record = Some(record).filter(|record| record.is_open_for(key, now))?;
        Some((record.grant.clone(), record.page.clone()?))
    }

    pub(super) fn opened(&self, grant: &Grant, page: Option<String>) {
        if let Some(record) = self.views().records.get_mut(&grant.address) {
            record.page = page;
        }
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
            .is_some_and(|forms| forms.knows(form, self.outside.clock.now()))
    }
}

/// The value of this cookie of ours, if it is there once. A page of another view can set cookies for the
/// whole host, with any bytes in them, so what isn't ours is passed over and never refused.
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

    fn record(person: &str, address: String) -> Record {
        let person = yours_testkit::build::person(person);
        let secret = |text: &str| Secret::new(text.to_owned());
        let (now, epoch) = (
            yours_testkit::build::school_time(),
            yours_testkit::build::epoch(1),
        );
        Record {
            number: 0,
            grant: Grant {
                address,
                session: secret("one"),
                person,
                show: Show::Current,
                binding: Binding {
                    version: yours_core::serves::AppVersion::Main,
                    epoch,
                    displayed: yours_core::serves::AppVersion::Main,
                    pass_epoch: epoch,
                    release: yours_testkit::build::release("release-1"),
                },
            },
            until: now.plus(3600),
            code: None,
            code_until: now,
            cookie: secret("cookie"),
            forms: Some(Issued::default()),
            has_loaded_again: false,
            has_shown: false,
            was_asked_for: false,
            page: None,
            second: None,
            pointing: None,
        }
    }

    /// Sixty-four people have as many views as they may, which fills the store.
    #[test]
    fn a_full_store_gives_up_the_oldest_ended_view_and_then_the_oldest_open_one() {
        let now = yours_testkit::build::school_time();
        let mut views = Views::default();
        let opens = |views: &mut Views, person: &str, name: String| {
            views.insert(record(person, name), now).unwrap();
            assert!(views.records.len() <= MAX_VIEWS);
        };
        for reload in 0..64 {
            for person in 0..64 {
                let (who, name) = (format!("person-{person}"), format!("{person}-{reload}"));
                opens(&mut views, &who, name);
            }
        }
        assert_eq!(views.records.len(), MAX_VIEWS);
        opens(&mut views, "somebody-new", "new".to_owned());
        // The very first view was ended long ago, and the 33rd of each person is still open.
        assert!(!views.records.contains_key("0-0") && views.records.contains_key("1-0"));
        assert!(views.records.contains_key("new"));
        views.records.retain(|_, view| view.forms.is_some());
        for number in views.records.len()..MAX_VIEWS {
            let person = format!("other-{}", number / 32);
            opens(&mut views, &person, format!("other-{number}"));
        }
        assert!(views.records.contains_key("0-32"));
        opens(&mut views, "one-more", "one more".to_owned());
        assert!(!views.records.contains_key("0-32") && views.records.contains_key("1-32"));
    }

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
