//! The second frame of our page on `app`, in which somebody points at a place (spec 12, part 2b). It shows a copy of their page,
//! and the known names in it are links of ours. **Its address answers only from our memory,** so no version hears what somebody
//! clicks there.

use super::{COOKIE, ENTER, Record, Views, cookie};
use crate::router::{OurPage, Router, Show, ViewError, headers};
use http::{HeaderValue, Method, Request, Response};
use std::sync::Arc;
use yours_core::ids::PersonId;
use yours_core::secret::Secret;
use yours_core::time::Time;
use yours_pages::point::{Pointed, takes};

/// So many seconds after "Show us the place" the copy is gone. Starting value.
const LIFE: u64 = 10 * 60;
/// The number of a place stands behind it.
const PLACE: &str = "/place/";

/// The page as it was when somebody asked to point at it.
struct Copied {
    page: Pointed,
    styles: Vec<String>,
}

impl Copied {
    /// A version chooses how large its files are, so what no copy will have in it is gone at once.
    fn new(page: Pointed, mut styles: Vec<String>) -> Self {
        styles.retain(|style| takes(style));
        Self { page, styles }
    }
}

/// One for each person. The next one takes its place, with another code and another cookie.
pub(super) struct Pointing {
    code: Option<Secret<String>>,
    code_until: Time,
    cookie: Secret<String>,
    until: Time,
    copied: Arc<Copied>,
    /// The number of the place that they clicked last.
    chosen: Option<usize>,
}

/// What somebody has clicked so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PointedAt {
    Nothing,
    /// Both names are from the list that the page was read with.
    Place {
        place: String,
        page: Option<String>,
    },
}

enum Wants {
    /// The code is right, and becomes the cookie.
    Enters(Secret<String>),
    Page,
}

/// Somebody may see this copy.
struct Seen {
    /// The address of the view that the copy belongs to.
    view: String,
    session: Secret<String>,
    person: PersonId,
    copied: Arc<Copied>,
    wants: Wants,
}

impl Record {
    /// The copy of a page is a page of theirs, so nobody keeps it longer than it is needed.
    pub(super) fn forgets(&mut self, now: Time) {
        let is_over = self.forms.is_none();
        self.pointing.take_if(|one| is_over || now >= one.until);
    }
}

impl Views {
    pub(super) fn forget(&mut self, now: Time) {
        for record in self.records.values_mut() {
            record.forgets(now);
        }
    }
}

impl Router {
    /// They want to point at this page of theirs. The code opens the copy once. `None`: the view is no open one of this session.
    pub fn points(
        &self,
        key: &Secret<String>,
        address: &str,
        page: Pointed,
        styles: Vec<String>,
    ) -> Option<Secret<String>> {
        let now = self.outside.clock.now();
        let (code, cookie) = (self.random(), self.random());
        let mut views = self.views();
        views.forget(now);
        let record = views.records.get(address)?;
        if !record.is_open_for(key, now) || record.second.is_none() {
            return None;
        }
        // Nobody points in two tabs at once, and a copy can be large.
        let person = record.grant.person.clone();
        let theirs = views.records.values_mut();
        for record in theirs.filter(|record| record.grant.person == person) {
            record.pointing = None;
        }
        let record = views.records.get_mut(address)?;
        record.pointing = Some(Pointing {
            code: Some(code.clone()),
            code_until: now.plus(self.settings.code_life.as_secs()),
            cookie,
            until: now.plus(LIFE),
            copied: Arc::new(Copied::new(page, styles)),
            chosen: None,
        });
        Some(code)
    }

    /// `None`: nobody points at anything in this view of this session, or no longer.
    pub fn pointed(&self, key: &Secret<String>, address: &str) -> Option<PointedAt> {
        let now = self.outside.clock.now();
        let mut views = self.views();
        let record = views.records.get_mut(address)?;
        record.forgets(now);
        if !record.is_open_for(key, now) {
            return None;
        }
        let pointing = record.pointing.as_ref()?;
        let page = &pointing.copied.page;
        let chosen = pointing.chosen.and_then(|number| page.places().get(number));
        Some(chosen.map_or(PointedAt::Nothing, |place| PointedAt::Place {
            place: place.clone(),
            page: page.page().map(str::to_owned),
        }))
    }

    pub fn ends_pointing(&self, key: &Secret<String>, address: &str) {
        let now = self.outside.clock.now();
        if let Some(record) = self.views().records.get_mut(address)
            && record.is_open_for(key, now)
        {
            record.pointing = None;
        }
    }

    /// `None`: whoever asks may see no copy at this address. Then they get the same answer as at any address that we don't know, so
    /// nobody learns whether somebody points there.
    pub(in crate::router) async fn second_frame(
        &self,
        request: &Request<Vec<u8>>,
    ) -> Option<Response<Vec<u8>>> {
        let seen = self.sees(request)?;
        let Ok(_slot) = self
            .requests
            .enter(&seen.session, self.settings.session_requests)
        else {
            return Some(self.closed(self.our_page(OurPage::Updating { typed: None })));
        };
        match self.session(&seen.session).await {
            Ok(session) if session.person == seen.person => {}
            // They have signed out since.
            Ok(_) | Err(ViewError::NoSession) => return None,
            Err(error) => {
                tracing::error!(%error, "nobody can say who points at a place");
                let page = OurPage::Failed {
                    offers_normal_app: false,
                    typed: None,
                };
                return Some(self.closed(self.our_page(page)));
            }
        }
        let answer = match &seen.wants {
            Wants::Enters(code) => self.entered(&self.use_second_code(&seen.view, code)?),
            Wants::Page => self.copy(request, &seen),
        };
        Some(self.closed(answer))
    }

    fn sees(&self, request: &Request<Vec<u8>>) -> Option<Seen> {
        let address = headers::address(request).ok()?;
        let path = request.uri().path_and_query()?.as_str();
        let now = self.outside.clock.now();
        let mut views = self.views();
        // Nearly every request is one for the app.
        if views.records.contains_key(address) {
            return None;
        }
        let mut records = views.records.values_mut();
        let record = records.find(|record| record.second.as_deref() == Some(address))?;
        record.forgets(now);
        let pointing = record.pointing.as_ref()?;
        if now >= record.until {
            return None;
        }
        let wants = match path.strip_prefix(ENTER) {
            Some(code) => {
                let known = pointing.code.as_ref()?;
                let is_right = known.expose() == code && now < pointing.code_until;
                if !is_right || request.method() != Method::GET {
                    return None;
                }
                Wants::Enters(known.clone())
            }
            None if cookie(request.headers(), COOKIE)? == pointing.cookie.expose() => Wants::Page,
            None => return None,
        };
        Some(Seen {
            view: record.grant.address.clone(),
            session: record.grant.session.clone(),
            person: record.grant.person.clone(),
            copied: pointing.copied.clone(),
            wants,
        })
    }

    /// The cookie for the copy, once.
    fn use_second_code(&self, view: &str, code: &Secret<String>) -> Option<Secret<String>> {
        let mut views = self.views();
        let pointing = views.records.get_mut(view)?.pointing.as_mut()?;
        pointing
            .code
            .take_if(|known| known.expose() == code.expose())?;
        Some(pointing.cookie.clone())
    }

    /// The copy, or the copy with a ring around the place that they have clicked.
    fn copy(&self, request: &Request<Vec<u8>>, seen: &Seen) -> Response<Vec<u8>> {
        let path = request.uri().path_and_query().map(|path| path.as_str());
        let number = match path {
            _ if request.method() != Method::GET => return self.our_page(OurPage::NoSuchPlace),
            Some("/") => None,
            path => {
                let number = path.and_then(|path| place(path, seen.copied.page.places().len()));
                let Some(number) = number else {
                    return self.our_page(OurPage::NoSuchPlace);
                };
                self.chooses(seen, number);
                Some(number)
            }
        };
        let styles: Vec<_> = seen.copied.styles.iter().map(String::as_str).collect();
        let html = seen.copied.page.copy(&styles, number);
        let mut answer = Response::new(html.into_bytes());
        let kind = HeaderValue::from_static("text/html; charset=utf-8");
        answer.headers_mut().insert("content-type", kind);
        answer
    }

    fn chooses(&self, seen: &Seen, number: usize) {
        let mut views = self.views();
        let record = views.records.get_mut(&seen.view);
        let pointing = record.and_then(|record| record.pointing.as_mut());
        // They may point anew by now, and then the number belongs to the copy before.
        if let Some(pointing) = pointing.filter(|one| Arc::ptr_eq(&one.copied, &seen.copied)) {
            pointing.chosen = Some(number);
        }
    }

    /// **As closed as it can be:** no script, no form, nothing from any address, and only our page may be around it. So a style of the
    /// version can load nothing either.
    fn closed(&self, answer: Response<Vec<u8>>) -> Response<Vec<u8>> {
        let mut answer = self.protect(answer, Some(Show::Current));
        let policy = format!(
            "default-src 'none'; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'; sandbox allow-same-origin; \
             frame-ancestors {}",
            self.outer_origin(Show::Current)
        );
        let policy = HeaderValue::from_str(&policy).unwrap_or(HeaderValue::from_static(
            "default-src 'none'; form-action 'none'; base-uri 'none'; sandbox; frame-ancestors 'none'",
        ));
        let headers = answer.headers_mut();
        headers.insert("content-security-policy", policy);
        answer
    }
}

/// The number in `/place/<number>`, as we write it into a link, and only of a place that is there.
fn place(path: &str, count: usize) -> Option<usize> {
    let number = path.strip_prefix(PLACE)?;
    let parsed: usize = number.parse().ok()?;
    (parsed < count && parsed.to_string() == number).then_some(parsed)
}

#[cfg(test)]
mod tests {
    use super::{Copied, place};
    use yours_pages::point::point;

    /// A version that sends files of 5 MiB would fill our memory with what nobody ever sees. (Found by vx-read.)
    #[test]
    fn a_style_that_no_copy_has_in_it_is_not_kept() {
        let page = point(b"<h1>Assignments</h1>", &["Assignments"])
            .ok()
            .unwrap();
        let usual = "h1{color:red}".to_owned();
        let too_large = " ".repeat(256 * 1024 + 1);
        let hostile = "p{}</style><a href=\"/place/0\">x</a>".to_owned();
        let copied = Copied::new(page, vec![too_large, usual.clone(), hostile]);
        assert_eq!(copied.styles, [usual]);
    }

    #[test]
    fn only_a_number_of_ours_is_a_place() {
        assert_eq!(
            (place("/place/0", 2), place("/place/1", 2)),
            (Some(0), Some(1))
        );
        for other in [
            "/place/2",
            "/place/+1",
            "/place/01",
            "/place/-1",
            "/place/",
            "/place/1?x",
            "/place/1/",
            "/1",
        ] {
            assert_eq!(place(other, 2), None, "{other}");
        }
    }
}
