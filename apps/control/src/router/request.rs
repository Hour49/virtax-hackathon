//! One request owns its admission, lease and pass. Only a complete, checked answer reaches a browser.

use super::forms::{self, Form};
use super::headers;
use super::routing::Route;
use super::views::{Authenticated, COOKIE, Grant};
use super::{GivenBack, OpenPage, OurPage, Passes, Router, Saves, Typed, ViewError};
use http::{HeaderValue, Request, Response};
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::ids::{ActionId, FormId, Hash, RequestId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::guest::{DialError, Limits, Method, PageRequest};
use yours_core::serves::{AppVersion, World};

#[cfg(test)]
mod tests;

struct Visit {
    grant: Grant,
    request: Request<Vec<u8>>,
    form: Option<Form>,
}

struct OpenPass<'a> {
    passes: &'a dyn Passes,
    request: Option<RequestId>,
}

impl OpenPass<'_> {
    fn close(&mut self) -> Saves {
        self.request
            .take()
            .map_or(Saves::Known, |request| self.passes.close(&request))
    }
}

impl Drop for OpenPass<'_> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

impl Visit {
    fn typed(&self) -> Option<Typed> {
        self.form.as_ref().map(|form| form.typed.clone())
    }

    fn failed(&self) -> OurPage {
        OurPage::Failed {
            offers_normal_app: self.grant.binding.displayed != AppVersion::Main,
            typed: self.typed(),
        }
    }

    fn moved(&self) -> OurPage {
        self.form
            .as_ref()
            .map_or(OurPage::Moved, |form| form.give_back(GivenBack::AppUpdated))
    }

    fn unknown(&self) -> OurPage {
        self.form.as_ref().map_or_else(
            || self.failed(),
            |form| OurPage::SaveUnknown {
                typed: form.typed.clone(),
            },
        )
    }

    fn route_error(&self, error: ViewError) -> OurPage {
        match error {
            // The session has ended. The text goes back, and nothing else does.
            ViewError::NoSession => self
                .form
                .as_ref()
                .map_or(OurPage::Refused, |form| form.give_back(GivenBack::FormOver)),
            ViewError::NoTrial => self.moved(),
            ViewError::Store(_) | ViewError::Ledger(_) => self.failed(),
        }
    }

    fn origin(&self, router: &Router) -> String {
        format!("{}://{}", router.settings.scheme, self.grant.address)
    }
}

impl Router {
    /// Dropping this future closes its pass and lease before releasing its gate admission.
    pub async fn answer(&self, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        if !headers::bounded(request.headers()) {
            return self.protect(self.our_page(OurPage::TooLarge), None);
        }
        let Ok(auth) = self.authenticate(&request) else {
            return self.protect(self.our_page(self.at_the_door(&request)), None);
        };
        let show = auth.grant.show;
        let response = self.authenticated(request, auth).await;
        self.protect(response, Some(show))
    }

    /// We don't know this view, for example after a restart. Nothing is sent to an app. A form that
    /// was sent from the same address gets its text back, because nobody else can see it there.
    fn at_the_door(&self, request: &Request<Vec<u8>>) -> OurPage {
        if request.body().len() > self.settings.request_bytes {
            return OurPage::TooLarge;
        }
        match headers::address(request) {
            Ok(address)
                if request.method() == http::Method::POST
                    && self.is_view_address(address)
                    && self.is_form(request, address) =>
            {
                forms::parse(request.body()).give_back(GivenBack::FormOver)
            }
            Ok(_) | Err(_) => OurPage::Refused,
        }
    }

    /// Any label directly under our host, whether or not there is such a view.
    fn is_view_address(&self, address: &str) -> bool {
        let label = address
            .strip_suffix(&self.settings.host)
            .and_then(|rest| rest.strip_suffix('.'));
        label.is_some_and(|label| {
            !label.is_empty() && label.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
    }

    async fn authenticated(
        &self,
        request: Request<Vec<u8>>,
        auth: Authenticated,
    ) -> Response<Vec<u8>> {
        if request.body().len() > self.settings.request_bytes {
            return self.our_page(OurPage::TooLarge);
        }
        let form = match *request.method() {
            http::Method::GET if request.body().is_empty() => None,
            http::Method::POST if self.is_form(&request, &auth.grant.address) => {
                Some(forms::parse(request.body()))
            }
            _ => return self.our_page(OurPage::Refused),
        };
        let visit = Visit {
            grant: auth.grant,
            request,
            form,
        };
        let Ok(_slot) = self
            .requests
            .enter(&visit.grant.session, self.settings.session_requests)
        else {
            return self.our_page(OurPage::Updating {
                typed: visit.typed(),
            });
        };
        if let Some(cookie) = auth.entered {
            return self.enter_view(&visit, cookie.expose()).await;
        }
        match self.session(&visit.grant.session).await {
            Ok(session) if session.person != visit.grant.person => {
                return self.our_page(OurPage::Refused);
            }
            Ok(_) => {}
            Err(error) => return self.our_page(visit.route_error(error)),
        }
        if self.view_is_over(&visit.grant) {
            return self.our_page(visit.moved());
        }
        if headers::single(visit.request.headers(), "sec-fetch-dest").ok() == Some("document") {
            return self.redirect(&format!("{}/", self.outer_origin(visit.grant.show)));
        }
        self.admitted(&visit).await
    }

    async fn admitted(&self, visit: &Visit) -> Response<Vec<u8>> {
        let Ok(_running) = self
            .gate
            .enter(self.settings.gate_places, self.settings.gate_time)
            .await
        else {
            return self.our_page(OurPage::Updating {
                typed: visit.typed(),
            });
        };
        let route = match self.route(&visit.grant.session, visit.grant.show).await {
            Ok(route) => route,
            Err(error) => return self.our_page(visit.route_error(error)),
        };
        if route.session.person != visit.grant.person {
            return self.our_page(OurPage::Refused);
        }
        if self.view_is_over(&visit.grant) || route.binding != visit.grant.binding {
            return self.our_page(visit.moved());
        }
        let form = match self.request_form(visit) {
            Ok(form) => form,
            Err(page) => return self.our_page(page),
        };
        self.forward(visit, &route, &form).await
    }

    fn is_form(&self, request: &Request<Vec<u8>>, address: &str) -> bool {
        let origin = format!("{}://{address}", self.settings.scheme);
        let same_origin =
            headers::single(request.headers(), "origin").ok() == Some(origin.as_str());
        let kind = headers::single(request.headers(), "content-type").ok();
        let form = kind.is_some_and(|kind| {
            kind.split(';').next().is_some_and(|mime| {
                mime.trim()
                    .eq_ignore_ascii_case("application/x-www-form-urlencoded")
            })
        });
        same_origin && form
    }

    async fn enter_view(&self, visit: &Visit, cookie: &str) -> Response<Vec<u8>> {
        match self.route(&visit.grant.session, visit.grant.show).await {
            Ok(route) if route.session.person != visit.grant.person => {
                return self.our_page(OurPage::Refused);
            }
            Ok(route) if route.binding != visit.grant.binding => {
                return self.our_page(visit.moved());
            }
            Ok(_) => {}
            Err(error) => return self.our_page(visit.route_error(error)),
        }
        // Our outer page is another site than this address wherever browsers refuse cookies for the
        // parent domain, so `Strict` would drop it in our frame. What protects a save is its `Origin`.
        let value =
            format!("{COOKIE}={cookie}; Path=/; Secure; HttpOnly; SameSite=None; Partitioned");
        let Ok(value) = HeaderValue::from_str(&value) else {
            return self.our_page(OurPage::Refused);
        };
        let mut response = self.redirect("/");
        response.headers_mut().insert("set-cookie", value);
        response
    }

    fn request_form(&self, visit: &Visit) -> Result<FormId, OurPage> {
        match &visit.form {
            Some(form) => {
                let id = form
                    .id
                    .as_ref()
                    .map_err(|_| form.give_back(GivenBack::FormOver))?;
                if !self.knows_form(&visit.grant, id) {
                    return Err(form.give_back(GivenBack::FormOver));
                }
                Ok(id.clone())
            }
            // The app always gets an ID, but nobody can send a form with this one.
            None if headers::is_part_of_a_page(visit.request.headers()) => {
                Ok(FormId::random(self.outside.ids.as_ref()))
            }
            None => self.issue_form(&visit.grant).map_err(|_| visit.failed()),
        }
    }

    async fn forward(&self, visit: &Visit, route: &Route, form: &FormId) -> Response<Vec<u8>> {
        // Validate outgoing headers before asking for a scarce machine.
        let request = match self.guest_request(visit, form) {
            Ok(request) => request,
            Err(_) => return self.our_page(OurPage::Refused),
        };
        let lease = self
            .outside
            .fleet
            .lease(&World::Live, &route.destination.serves);
        let lease = match tokio::time::timeout(self.settings.machine_time, lease).await {
            Ok(Ok(lease)) => lease,
            Err(_) | Ok(Err(FleetError::Full | FleetError::StillStarting)) => {
                return self.our_page(OurPage::Starting {
                    typed: visit.typed(),
                });
            }
            Ok(Err(
                FleetError::CannotStart { .. }
                | FleetError::NotBuilt
                | FleetError::OtherBase
                | FleetError::Platform(_)
                | FleetError::Ledger(_),
            )) => return self.our_page(visit.failed()),
        };
        self.in_machine(visit, route, form, request, lease).await
    }

    fn guest_request(&self, visit: &Visit, form: &FormId) -> Result<PageRequest, headers::Invalid> {
        let mut headers = headers::to_app(visit.request.headers())?;
        headers.push(("x-app-form-id".into(), form.to_string()));
        let method = if visit.form.is_some() {
            Method::Post
        } else {
            Method::Get
        };
        let path = visit
            .request
            .uri()
            .path_and_query()
            .ok_or(headers::Invalid::Target)?
            .as_str()
            .to_owned();
        Ok(PageRequest {
            method,
            path,
            headers,
            body: visit.request.body().clone(),
        })
    }

    fn open_page(
        &self,
        visit: &Visit,
        route: &Route,
        form: &FormId,
        lease: &Lease,
    ) -> Result<OpenPage, serde_json::Error> {
        let action = if visit.form.is_some() {
            forms::action(form, &visit.request.uri().to_string(), visit.request.body())?
        } else {
            ActionId(Hash::of(
                RequestId::random(self.outside.ids.as_ref())
                    .as_str()
                    .as_bytes(),
            ))
        };
        let about = PassFor {
            person: route.session.person.clone(),
            app_version: route.destination.serves.app_version(),
            epoch: route.destination.epoch,
            release: route.binding.release.clone(),
            machine: lease.machine().clone(),
            action,
            request: RequestId::random(self.outside.ids.as_ref()),
        };
        Ok(OpenPage {
            pass: Pass::new(about, self.outside.clock.now()),
            form: visit.form.as_ref().map(|_| form.clone()),
            may_write: visit.form.is_some(),
        })
    }

    async fn in_machine(
        &self,
        visit: &Visit,
        route: &Route,
        form: &FormId,
        mut request: PageRequest,
        lease: Lease,
    ) -> Response<Vec<u8>> {
        let Ok(page) = self.open_page(visit, route, form, &lease) else {
            return self.our_page(visit.failed());
        };
        let Ok(token) = self.outside.passes.open(&page) else {
            return self.our_page(visit.failed());
        };
        let mut opened = OpenPass {
            passes: self.outside.passes.as_ref(),
            request: Some(page.pass.request),
        };
        request
            .headers
            .push(("x-app-pass".into(), token.expose().clone()));
        let time = self
            .settings
            .answer_time
            .min(std::time::Duration::from_secs(59));
        let limits = Limits {
            time,
            bytes: self.settings.answer_bytes,
        };
        let answer = self.outside.dialer.send(lease.machine(), &request, limits);
        let answer = tokio::time::timeout(limits.time, answer).await;
        let saves = opened.close();
        if answer.as_ref().is_ok_and(|answer| answer.is_ok()) {
            lease.finish();
        }
        if saves == Saves::Uncertain {
            return self.our_page(visit.unknown());
        }
        match answer {
            Ok(Ok(page)) => {
                let (origin, limit) = (visit.origin(self), self.settings.answer_bytes);
                headers::from_app(page, &origin, visit.request.uri(), limit)
                    .unwrap_or_else(|_| self.our_page(visit.unknown()))
            }
            Ok(Err(DialError::NotReached { .. })) => self.our_page(visit.failed()),
            Err(_) | Ok(Err(DialError::NoAnswer { .. } | DialError::TooLarge)) => {
                self.our_page(visit.unknown())
            }
        }
    }
}
