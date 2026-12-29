//! One request owns its admission, lease and pass. Only a complete, checked answer reaches a browser.

use super::forms::{self, Form};
use super::gate::{Kind, Running};
use super::headers;
use super::no_machine::Why;
use super::routing::Route;
use super::views::{Authenticated, COOKIE, Grant};
use super::{
    AGAIN, Ended, GivenBack, OpenPage, OurPage, Passes, Router, Saves, Show, Typed, ViewError,
};
use http::{HeaderValue, Request, Response};
use yours_core::choice::Notice;
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::ids::{FormId, RequestId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::FleetError;
use yours_core::ports::guest::{DialError, Limits, Method, Page, PageRequest};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};

mod again;
#[cfg(test)]
mod tests;

pub use again::NoPage;

struct Visit {
    grant: Grant,
    request: Request<Vec<u8>>,
    form: Option<Form>,
    /// Nobody sees the answer: we read it ourselves.
    is_for_us: bool,
}

/// It comes with each answer of the app, so that nobody takes a page of ours for one. No browser sees it.
#[derive(Clone)]
struct OfTheApp;

/// Everything is asked and checked, and nothing was sent yet.
struct Ready {
    route: Route,
    form: FormId,
    request: PageRequest,
    lease: Lease,
}

struct OpenPass<'a> {
    passes: &'a dyn Passes,
    request: Option<RequestId>,
}

impl OpenPass<'_> {
    /// `None`: it is closed already.
    fn end(&mut self) -> Option<Ended> {
        self.request
            .take()
            .map(|request| self.passes.close(&request))
    }

    fn close(&mut self) -> Saves {
        self.end().map_or(Saves::Known, |ended| ended.saves)
    }
}

impl Drop for OpenPass<'_> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

impl Visit {
    fn typed(&self) -> Option<Typed> {
        self.form
            .as_ref()
            .map(|_| forms::typed(self.request.body()))
    }

    fn failed(&self) -> OurPage {
        OurPage::Failed {
            // The bar of a trial has no link to it, and their own app is as it was.
            offers_normal_app: self.grant.binding.displayed != AppVersion::Main
                && self.grant.show != Show::Trial,
            typed: self.typed(),
        }
    }

    fn updating(&self) -> OurPage {
        OurPage::Updating {
            typed: self.typed(),
        }
    }

    fn give_back(&self, why: GivenBack) -> Option<OurPage> {
        self.typed().map(|typed| OurPage::GivenBack { why, typed })
    }

    fn moved(&self) -> OurPage {
        self.give_back(GivenBack::AppUpdated)
            .unwrap_or(OurPage::Moved)
    }

    /// The view and what is true now don't fit together any more. No text is lost: a save gets it back.
    async fn over(&self, router: &Router, route: &Route) -> OurPage {
        let binding = &self.grant.binding;
        let is_updated = route.binding.release != binding.release;
        if !is_updated || self.form.is_some() || self.grant.show == Show::Trial {
            return self.moved();
        }
        // The release is another one, that is certain. What it means for this person may not be known.
        let notice = match router.notice(route, self.grant.show).await {
            Ok(Some(notice)) if notice != Notice::VersionCannotStart => notice,
            Ok(_) | Err(_) => Notice::AppUpdated,
        };
        OurPage::AfterUpdate { notice }
    }

    fn unknown(&self) -> OurPage {
        self.typed()
            .map_or_else(|| self.failed(), |typed| OurPage::SaveUnknown { typed })
    }

    fn too_many_saves(&self) -> OurPage {
        self.typed()
            .map_or_else(|| self.failed(), |typed| OurPage::TooManySaves { typed })
    }

    fn not_in_a_trial(&self) -> OurPage {
        self.typed()
            .map_or_else(|| self.failed(), |typed| OurPage::NotInATrial { typed })
    }

    fn route_error(&self, router: &Router, error: &ViewError) -> OurPage {
        router
            .no_machine
            .say_failed(error, router.outside.clock.now());
        match error {
            // The session has ended. The text goes back, and nothing else does.
            ViewError::NoSession => OurPage::SignedOut {
                typed: self.typed(),
            },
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
        if headers::single(request.headers(), "sec-fetch-dest").ok() == Some("document") {
            return self.protect(self.outside_the_frame(&request), None);
        }
        if let Some(answer) = self.second_frame(&request).await {
            return answer;
        }
        let Ok(auth) = self.authenticate(&request) else {
            return self.protect(self.our_page(self.at_the_door(&request)), None);
        };
        let show = auth.grant.show;
        let response = self.authenticated(request, auth).await;
        self.protect(response, Some(show))
    }

    /// A page in a tab of its own. Chromium doesn't send our cookie there, so the answer never depends on
    /// it, and nobody learns whether there is such a view.
    fn outside_the_frame(&self, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
        let is_ours = headers::address(request).is_ok_and(|address| self.is_view_address(address));
        if is_ours && request.method() == http::Method::GET {
            return self.redirect(&format!("{}/", self.outer_origin(Show::Current)));
        }
        self.our_page(self.at_the_door(request))
    }

    /// We don't know this view, for example after a restart, or the key doesn't fit. Nothing is sent to an
    /// app, and the answer depends only on the request: nobody learns whether there is such a view. A form
    /// that was sent from the same address gets its text back, because nobody else can see it there.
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
                match forms::parse(request.body()) {
                    Ok(_) => forms::give_back(GivenBack::FormOver, request.body()),
                    Err(forms::TooManyFields) => OurPage::TooLarge,
                }
            }
            Ok(_) | Err(_) => OurPage::NotOpen,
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
                match forms::parse(request.body()) {
                    Ok(form) => Some(form),
                    Err(forms::TooManyFields) => return self.our_page(OurPage::TooLarge),
                }
            }
            _ => return self.our_page(OurPage::Refused),
        };
        let visit = Visit {
            grant: auth.grant,
            request,
            form,
            is_for_us: false,
        };
        let Ok(_slot) = self
            .requests
            .enter(&visit.grant.session, self.settings.session_requests)
        else {
            return self.our_page(visit.updating());
        };
        if let Some(code) = auth.code {
            return self.enter_view(&visit, &code).await;
        }
        match self.session(&visit.grant.session).await {
            Ok(session) if session.person != visit.grant.person => {
                return self.our_page(OurPage::Refused);
            }
            Ok(_) => {}
            // While a switch goes back, the database can be away. Whoever waits is asked again.
            Err(ViewError::Store(_)) if self.gate.is_closed() => {}
            Err(error) => return self.our_page(visit.route_error(self, &error)),
        }
        if self.view_is_over(&visit.grant) {
            return self.our_page(visit.moved());
        }
        let answer = self.admitted(&visit).await;
        self.remember_page(&visit, &answer);
        answer
    }

    /// A page view that runs when the gate closes ends at once, whatever its app does. Then it waits like
    /// a new one and asks again, because it cannot have saved anything.
    async fn admitted(&self, visit: &Visit) -> Response<Vec<u8>> {
        let kind = match visit.form {
            Some(_) => Kind::Save,
            None => Kind::View,
        };
        let (places, time) = (self.settings.gate_places, self.settings.gate_time);
        loop {
            let entered = self.gate.enter(kind, places, time);
            let Ok(running) = entered.await else {
                return self.our_page(visit.updating());
            };
            let answer = self.running(visit, &running);
            if visit.form.is_some() {
                return answer.await;
            }
            tokio::select! {
                biased;
                answer = answer => return answer,
                () = running.view_is_over() => {}
            }
        }
    }

    async fn running(&self, visit: &Visit, running: &Running<'_>) -> Response<Vec<u8>> {
        let ready = tokio::select! {
            biased;
            ready = self.prepare(visit) => ready,
            // Nothing was sent.
            () = running.save_is_over() => Err(visit.updating()),
        };
        match ready {
            Ok(ready) => self.in_machine(visit, ready, running).await,
            Err(page) => {
                // The answer to a form stays: it has what they typed, and would send it again.
                let again = matches!(page, OurPage::Starting { typed: None })
                    && headers::is_the_page(visit.request.headers());
                let mut answer = self.our_page(page);
                if again {
                    let seconds = HeaderValue::from_static(AGAIN);
                    answer.headers_mut().insert("refresh", seconds);
                }
                answer
            }
        }
    }

    async fn prepare(&self, visit: &Visit) -> Result<Ready, OurPage> {
        let route = match self.route(&visit.grant.session, visit.grant.show).await {
            Ok(route) => route,
            Err(error) => return Err(visit.route_error(self, &error)),
        };
        if route.session.person != visit.grant.person {
            return Err(OurPage::Refused);
        }
        if self.view_is_over(&visit.grant) || route.binding != visit.grant.binding {
            return Err(visit.over(self, &route).await);
        }
        let form = self.request_form(visit)?;
        // Validate outgoing headers before asking for a scarce machine.
        let request = self
            .guest_request(visit, &form)
            .map_err(|_| OurPage::Refused)?;
        let lease = self.lease(visit, &route).await?;
        Ok(Ready {
            route,
            form,
            request,
            lease,
        })
    }

    fn is_form(&self, request: &Request<Vec<u8>>, address: &str) -> bool {
        let origin = format!("{}://{address}", self.settings.scheme);
        let same_origin =
            headers::single(request.headers(), "origin").ok() == Some(origin.as_str());
        same_origin && headers::has_a_form(request.headers())
    }

    async fn enter_view(&self, visit: &Visit, code: &Secret<String>) -> Response<Vec<u8>> {
        let mut route = self.route(&visit.grant.session, visit.grant.show).await;
        if matches!(route, Err(ViewError::Store(_) | ViewError::Ledger(_))) && self.gate.is_closed()
        {
            let (places, time) = (self.settings.gate_places, self.settings.gate_time);
            let waits = self.gate.enter(Kind::View, places, time);
            if waits.await.is_err() {
                return self.our_page(visit.updating());
            }
            route = self.route(&visit.grant.session, visit.grant.show).await;
        }
        match route {
            Ok(route) if route.session.person != visit.grant.person => {
                return self.our_page(OurPage::Refused);
            }
            Ok(route) if route.binding != visit.grant.binding => {
                return self.our_page(visit.over(self, &route).await);
            }
            Ok(_) => {}
            Err(error) => return self.our_page(visit.route_error(self, &error)),
        }
        // Only now, so that somebody who hears "try again" can.
        let Some(cookie) = self.use_code(&visit.grant, code) else {
            return self.our_page(OurPage::NotOpen);
        };
        self.entered(&cookie)
    }

    /// The code was right, and from here on the cookie is.
    pub(super) fn entered(&self, cookie: &Secret<String>) -> Response<Vec<u8>> {
        // Our outer page is another site than this address wherever browsers refuse cookies for the
        // parent domain, so `Strict` would drop it in our frame. What protects a save is its `Origin`.
        let value = format!(
            "{COOKIE}={}; Path=/; Secure; HttpOnly; SameSite=None; Partitioned",
            cookie.expose()
        );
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
                    .map_err(|_| forms::give_back(GivenBack::FormOver, visit.request.body()))?;
                if !self.knows_form(&visit.grant, id) {
                    return Err(forms::give_back(GivenBack::FormOver, visit.request.body()));
                }
                Ok(id.clone())
            }
            // The app always gets an ID, but nobody can send a form with this one.
            None if visit.is_for_us || headers::is_part_of_a_page(visit.request.headers()) => {
                Ok(FormId::random(self.outside.ids.as_ref()))
            }
            None => self.issue_form(&visit.grant).map_err(|_| visit.failed()),
        }
    }

    async fn lease(&self, visit: &Visit, route: &Route) -> Result<Lease, OurPage> {
        let lease = self
            .outside
            .fleet
            .lease(&World::Live, &route.destination.serves);
        let why = match tokio::time::timeout(self.settings.machine_time, lease).await {
            Ok(Ok(lease)) => return Ok(lease),
            Err(_) => Why::NoAnswerInTime,
            Ok(Err(FleetError::StillStarting)) => Why::StillStarting,
            Ok(Err(FleetError::Full)) => Why::Full,
            Ok(Err(
                FleetError::CannotStart { .. }
                | FleetError::NotBuilt
                | FleetError::OtherBase
                | FleetError::Platform(_)
                | FleetError::Ledger(_),
            )) => return Err(visit.failed()),
        };
        self.no_machine.say(why, self.outside.clock.now());
        Err(OurPage::Starting {
            typed: visit.typed(),
        })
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
            forms::no_action(self.outside.ids.as_ref())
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
        ready: Ready,
        running: &Running<'_>,
    ) -> Response<Vec<u8>> {
        let Ready {
            route,
            form,
            mut request,
            lease,
        } = ready;
        let Ok(page) = self.open_page(visit, &route, &form, &lease) else {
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
        let machine = lease.machine().clone();
        let answer = self.outside.dialer.send(&machine, &request, limits);
        let mut answer = std::pin::pin!(tokio::time::timeout(limits.time, answer));
        let answer = tokio::select! {
            biased;
            answer = &mut answer => answer.ok(),
            () = running.save_is_over() => None,
        };
        // The request may still run in the machine. From here on it can save nothing.
        let ended = opened.end();
        if answer.as_ref().is_some_and(Result::is_ok) {
            lease.finish();
        }
        match ended.map(|ended| ended.saves) {
            Some(Saves::Uncertain) => return self.our_page(visit.unknown()),
            Some(Saves::TooMany) => return self.our_page(visit.too_many_saves()),
            Some(Saves::NotInATrial) => return self.our_page(visit.not_in_a_trial()),
            Some(Saves::Known) | None => {}
        }
        // A save has its own pages, and is never sent again.
        let is_slow = visit.form.is_none() && ended.is_some_and(|ended| ended.data_took_too_long);
        self.shown(visit, self.answered(visit, answer), is_slow)
    }

    /// `is_slow`: we gave up a read of this page view. The app heard only "refused", so an error page of
    /// its own would say something wrong.
    fn shown(
        &self,
        visit: &Visit,
        answer: Result<Response<Vec<u8>>, OurPage>,
        is_slow: bool,
    ) -> Response<Vec<u8>> {
        let is_the_page = !visit.is_for_us && headers::is_the_page(visit.request.headers());
        let is_usable = matches!(&answer, Ok(answer) if answer.status().as_u16() < 400);
        if is_slow && !is_usable {
            let loads_again = is_the_page && self.may_load_again(&visit.grant);
            return self.our_page(OurPage::SlowData { loads_again });
        }
        match answer {
            Ok(answer) => {
                // A version could redirect from address to address, so a redirect is no page.
                if is_the_page && !answer.status().is_redirection() {
                    self.shows_the_app(&visit.grant);
                }
                answer
            }
            Err(page) => self.our_page(page),
        }
    }

    /// `None`: the app took too long. An error is our page in place of its answer.
    fn answered(
        &self,
        visit: &Visit,
        answer: Option<Result<Page, DialError>>,
    ) -> Result<Response<Vec<u8>>, OurPage> {
        match answer {
            Some(Ok(page)) => {
                let (origin, limit) = (visit.origin(self), self.settings.answer_bytes);
                let answer = headers::from_app(page, &origin, visit.request.uri(), limit);
                let mut answer = answer.map_err(|_| visit.unknown())?;
                answer.extensions_mut().insert(OfTheApp);
                Ok(answer)
            }
            Some(Err(DialError::NotReached { .. })) => Err(visit.failed()),
            None | Some(Err(DialError::NoAnswer { .. } | DialError::TooLarge)) => {
                Err(visit.unknown())
            }
        }
    }
}
