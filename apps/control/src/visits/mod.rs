//! `Observations`: visits to the app of a test world, for checks and for the tests of an update.
//!
//! It stands next to the router and uses its rules for forms and headers, so that they exist once. The
//! operations of a visit are written down where every data request is decided, in `crates/access`. So
//! the version can't change the list, and nobody else can put something into it.

mod forms;

use self::forms::Forms;
use crate::router::forms as rules;
use crate::router::{GivenBack, OurPage, headers};
use http::{HeaderMap, HeaderName, HeaderValue, Response, Uri};
use serde_json::Value;
use std::fmt::Display;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use yours_access::{Access, ActivePage, Watched};
use yours_core::Answer;
use yours_core::access::{Arrival, Refusal, Wishes, check_arrival};
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::ids::{FormId, MachineId, PersonId, RequestId, TestWorldId};
use yours_core::machine::{MachineState, Purpose};
use yours_core::ports::guest::{APP_HOST, DialError, Dialer, Limits, Method, Page, PageRequest};
use yours_core::ports::ledger::{Ledger, LedgerError};
use yours_core::ports::live::{LiveStore, ReleaseState, StoreError};
use yours_core::ports::system::{Clock, Ids};
use yours_core::ports::versions::{DataOperation, Observation, Observations, VisitError};
use yours_core::serves::{AppVersion, World};
use yours_core::time::Time;

/// How many operations of one visit are written down. An app that makes more is broken.
pub const MOST_OPERATIONS: usize = 1000;

pub struct Outside {
    pub live: Arc<dyn LiveStore>,
    pub release: Arc<dyn ReleaseState>,
    pub ledger: Arc<dyn Ledger>,
    /// The same one as behind the data endpoint.
    pub access: Arc<Access>,
    pub dialer: Arc<dyn Dialer>,
    /// For passes and forms. Waiting uses tokio's time.
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// What the app is told that the time is, in every test world (spec 07).
    pub fixed_time: Time,
    /// These four as in the router.
    pub request_bytes: usize,
    pub answer_bytes: usize,
    pub answer_time: Duration,
    pub form_life: Duration,
}

impl Settings {
    pub fn new(fixed_time: Time) -> Self {
        let router = crate::router::Settings::new("http", "localhost");
        Self {
            fixed_time,
            request_bytes: router.request_bytes,
            answer_bytes: router.answer_bytes,
            answer_time: router.answer_time,
            form_life: router.form_life,
        }
    }
}

/// Use one for the whole program: it remembers the forms that it gave out.
pub struct Visits {
    outside: Outside,
    settings: Settings,
    forms: Mutex<Forms>,
}

/// The app of a test world, and the pass with which this person may use it there.
struct Allowed {
    world: World,
    pass: Pass,
}

/// What is sent, once every rule of the router has said yes.
struct Ready {
    request: PageRequest,
    /// For the address of a redirect.
    uri: Uri,
    /// The form that came with a POST.
    form: Option<FormId>,
    /// A picture or a script, say. The app gets a form ID that nobody can send.
    is_part_of_a_page: bool,
}

/// Closes the pass and forgets the recording, also when the visit is dropped half way.
struct OpenVisit<'a> {
    access: &'a Access,
    request: RequestId,
}

impl OpenVisit<'_> {
    fn end(&self) -> Option<Watched> {
        self.access.end_watched(&self.request)
    }
}

impl Drop for OpenVisit<'_> {
    fn drop(&mut self) {
        // After `end` there is nothing left.
        let _ = self.end();
    }
}

impl Visits {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self {
            outside,
            settings,
            forms: Mutex::default(),
        }
    }

    async fn visited(
        &self,
        machine: &MachineId,
        person: &PersonId,
        request: &PageRequest,
    ) -> Result<Observation, VisitError> {
        let Allowed { world, mut pass } = self.allowed(machine, person).await?;
        let ready = match self.prepare(machine, person, request) {
            Ok(ready) => ready,
            Err(page) => return Ok(ours(&page)),
        };
        let Ready {
            mut request,
            uri,
            form,
            is_part_of_a_page,
        } = ready;
        let form_id = match &form {
            Some(form) => form.clone(),
            None if is_part_of_a_page => FormId::random(self.outside.ids.as_ref()),
            None => self.issue_form(machine, person)?,
        };
        let header = ("x-app-form-id".to_owned(), form_id.to_string());
        request.headers.push(header);
        if let Some(form) = &form {
            let action = rules::action(form, &request.path, &request.body);
            pass.action = action.map_err(|error| failed(&error))?;
        }
        let id = pass.request.clone();
        let page = ActivePage {
            pass,
            world,
            may_write: form.is_some(),
            form,
            fixed_time: Some(self.settings.fixed_time),
        };
        let access = &self.outside.access;
        let token = access.open_watched(page, MOST_OPERATIONS);
        let token = token.map_err(|error| failed(&error))?;
        let open = OpenVisit {
            access,
            request: id,
        };
        let token = ("x-app-pass".to_owned(), token.expose().clone());
        request.headers.push(token);

        let limits = Limits {
            // The pass works for a minute.
            time: self.settings.answer_time.min(Duration::from_secs(59)),
            bytes: self.settings.answer_bytes,
        };
        let answer = self.outside.dialer.send(machine, &request, limits);
        let answer = tokio::time::timeout(limits.time, answer).await;
        // The request may still run in the machine. From here on it can save nothing.
        let watched = open.end();
        let watched = watched.ok_or_else(|| failed(&"the recording of the visit is gone"))?;
        let operations = operations(watched)?;
        let page = answer.map_err(|_| no_answer(&"the app took too long"))??;
        // The app knows no other address of its own than the one that `with_errors` takes out.
        let page = headers::with_errors(page, &format!("http://{APP_HOST}"), &uri, limits.bytes);
        let page = page.map_err(|error| not_shown(&error))?;
        Ok(Observation {
            page: as_page(page)?,
            operations,
            form_id: Some(form_id),
        })
    }

    /// Everything that has to fit before anything is sent. What we don't check here would look like a
    /// refused operation later, and a good version would fail its check.
    async fn allowed(&self, id: &MachineId, person: &PersonId) -> Result<Allowed, VisitError> {
        let machine = self.outside.ledger.machine(id).await.map_err(from_ledger)?;
        let machine = machine.ok_or(VisitError::NotATest)?;
        let Purpose::App(serves) = &machine.purpose else {
            return Err(VisitError::NotATest);
        };
        if machine.world == World::Live || machine.state == MachineState::Gone {
            return Err(VisitError::NotATest);
        }
        let world = machine.world.clone();
        let version = serves.app_version();
        let row = self.outside.live.access(&world, person).await?;
        let row =
            row.ok_or_else(|| failed(&format!("{person} is nobody in the test world of {id}")))?;
        let release = self.outside.release.live(&world).await?.release;

        let now = self.outside.clock.now();
        // The store of a test world has this time, also for the end of a trial. A pass has the real one.
        let told = self.settings.fixed_time;
        let trial = row.trial_at(told).filter(|trial| {
            *row.version() != version && version == AppVersion::Wish(trial.version.clone())
        });
        let about = PassFor {
            person: person.clone(),
            app_version: version.clone(),
            epoch: trial.map_or(row.epoch(), |trial| trial.epoch),
            release: release.clone(),
            machine: id.clone(),
            action: rules::no_action(self.outside.ids.as_ref()),
            request: RequestId::random(self.outside.ids.as_ref()),
        };
        let pass = Pass::new(about, now);
        // The same decision as for each data request.
        let arrival = Arrival {
            machine: Some(&machine),
            pass: Some(&pass),
            page_is_open: true,
            wishes: &Wishes::default(),
        };
        let decided = check_arrival(arrival, now)
            .and_then(|arrived| arrived.admit(&row, &release, told).map(|_| ()));
        match decided {
            Ok(()) => Ok(Allowed { world, pass }),
            Err(why @ Refusal::MachineNotRunning) => Err(VisitError::Dial(DialError::NotReached {
                why: why.to_string(),
            })),
            Err(why) => Err(failed(&format!(
                "{person} may not use {version} in the test world of {id}: {why}"
            ))
            .into()),
        }
    }

    /// By the rules of the router, in its order. `Err`: the page that a person would see instead.
    fn prepare(
        &self,
        machine: &MachineId,
        person: &PersonId,
        request: &PageRequest,
    ) -> Result<Ready, OurPage> {
        let came = header_map(&request.headers).ok_or(OurPage::Refused)?;
        if !headers::bounded(&came) || request.body.len() > self.settings.request_bytes {
            return Err(OurPage::TooLarge);
        }
        let form = match request.method {
            Method::Get if request.body.is_empty() => None,
            Method::Post if headers::has_a_form(&came) => {
                Some(rules::parse(&request.body).map_err(|_| OurPage::TooLarge)?)
            }
            Method::Get | Method::Post => return Err(OurPage::Refused),
        };
        let uri = target(&request.path).ok_or(OurPage::Refused)?;
        let to_app = headers::to_app(&came).map_err(|_| OurPage::Refused)?;
        let now = self.outside.clock.now();
        let form = match form {
            Some(form) => {
                let known = form.id.ok();
                let known = known.filter(|id| self.forms().knows(machine, person, id, now));
                let over = || rules::give_back(GivenBack::FormOver, &request.body);
                Some(known.ok_or_else(over)?)
            }
            None => None,
        };
        Ok(Ready {
            request: PageRequest {
                method: request.method,
                path: uri.to_string(),
                headers: to_app,
                body: request.body.clone(),
            },
            uri,
            form,
            is_part_of_a_page: headers::is_part_of_a_page(&came),
        })
    }

    fn issue_form(&self, machine: &MachineId, person: &PersonId) -> Result<FormId, StoreError> {
        let (ids, now) = (self.outside.ids.as_ref(), self.outside.clock.now());
        let life = self.settings.form_life;
        let issued = self.forms().issue(machine, person, ids, now, life);
        issued.map_err(|error| failed(&error))
    }

    /// Nothing panics while it is locked, so the map is never half changed.
    fn forms(&self) -> MutexGuard<'_, Forms> {
        self.forms.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn failed(why: &dyn Display) -> StoreError {
    StoreError::Failed {
        why: why.to_string(),
    }
}

fn from_ledger(error: LedgerError) -> StoreError {
    match error {
        LedgerError::Damaged { why } => StoreError::Damaged { why },
        LedgerError::Missing
        | LedgerError::AlreadyThere
        | LedgerError::Changed
        | LedgerError::Failed { .. } => failed(&error),
    }
}

fn no_answer(why: &dyn Display) -> DialError {
    DialError::NoAnswer {
        why: why.to_string(),
    }
}

/// The errors name the rule, and never what the app said.
fn not_shown(why: &dyn Display) -> VisitError {
    VisitError::NotShown {
        why: why.to_string(),
    }
}

/// A page that a person would see from us. Only its status counts here.
fn ours(page: &OurPage) -> Observation {
    Observation {
        page: Page {
            status: page.status(),
            headers: vec![],
            body: vec![],
        },
        operations: vec![],
        form_id: None,
    }
}

/// `None`: no browser sends these.
fn header_map(headers: &[(String, String)]) -> Option<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
        map.append(name, HeaderValue::from_str(value).ok()?);
    }
    Some(map)
}

fn target(path: &str) -> Option<Uri> {
    let uri: Uri = path.parse().ok()?;
    headers::is_a_path(&uri).then_some(uri)
}

/// Whatever says that we don't know enough goes before the page: the app may say anything.
fn operations(watched: Watched) -> Result<Vec<DataOperation>, VisitError> {
    if watched.save_uncertain {
        return Err(no_answer(&"we don't know whether a save was done").into());
    }
    if let Some(failure) = watched.failure {
        return Err(failed(&failure).into());
    }
    if watched.too_many {
        return Err(DialError::TooLarge.into());
    }
    Ok(watched.operations)
}

fn as_page(response: Response<Vec<u8>>) -> Result<Page, VisitError> {
    let (head, body) = response.into_parts();
    let headers = head.headers.iter().map(|(name, value)| {
        let value = value.to_str().map_err(|error| not_shown(&error))?;
        Ok((name.to_string(), value.to_owned()))
    });
    Ok(Page {
        status: head.status.as_u16(),
        headers: headers.collect::<Result<_, VisitError>>()?,
        body,
    })
}

impl Observations for Visits {
    fn visit<'a>(
        &'a self,
        machine: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(self.visited(machine, person, request))
    }

    fn record<'a>(
        &'a self,
        world: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        Box::pin(async move {
            let world = World::Test(world.clone());
            self.outside.live.record(&world, person, record).await
        })
    }
}
