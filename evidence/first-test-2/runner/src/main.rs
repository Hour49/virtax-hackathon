//! Runs a check with the product's own runner, `crates/checks`, at the class app's development router:
//! `ft2-runner <check.json> <address of the router>`. What it prints and how it ends is what `run_check` in
//! `../ft2.py` expects.
//!
//! It only fetches and translates. Every decision about a step is made in the library.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Display;
use std::io::ErrorKind;
use std::pin::pin;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;
use yours_checks::run::Runner;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::formats::class_app_v1::ExtraRef;
use yours_core::ids::{FamilyId, MachineId, PersonId, TestWorldId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::{DialError, Method, Page, PageRequest};
use yours_core::ports::live::StoreError;
use yours_core::ports::versions::{
    CheckError, CheckRun, Checks, Observation, Observations, StepRun, VisitError,
};

/// The only family of small records that the development stand-in for the data service knows.
const FAMILY: &str = "family-steps";

/// The development router. It signs somebody in at `/__dev/as/<person>`, and `/__test/state` has what is saved.
struct Router {
    address: String,
    http: ureq::Agent,
    cookies: Mutex<BTreeMap<PersonId, String>>,
}

impl Router {
    fn new(address: &str) -> Self {
        let settings = ureq::Agent::config_builder()
            // The library decides about them.
            .max_redirects(0)
            .http_status_as_error(false)
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(30)));
        Self {
            address: address.to_owned(),
            http: settings.build().into(),
            cookies: Mutex::default(),
        }
    }

    /// The cookie of this person, who is signed in once.
    fn cookie(&self, person: &PersonId) -> Result<String, DialError> {
        let mut cookies = self.cookies.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cookie) = cookies.get(person) {
            return Ok(cookie.clone());
        }
        let not_reached = |why: String| DialError::NotReached { why };
        let answer = self.http.get(format!("{}/__dev/as/{person}", self.address));
        let answer = answer
            .call()
            .map_err(|error| not_reached(error.to_string()))?;
        let cookie = answer.headers().get("set-cookie");
        let cookie = cookie.and_then(|cookie| cookie.to_str().ok()?.split(';').next());
        let refused = || not_reached(format!("no sign-in, status {}", answer.status()));
        let cookie = cookie.ok_or_else(refused)?.to_owned();
        cookies.insert(person.clone(), cookie.clone());
        Ok(cookie)
    }

    fn send(&self, person: &PersonId, request: &PageRequest) -> Result<Page, DialError> {
        let cookie = self.cookie(person)?;
        let address = format!("{}{}", self.address, request.path);
        let answer = match request.method {
            Method::Get => self.http.get(address).header("cookie", cookie).call(),
            Method::Post => {
                let form = self.http.post(address).header("cookie", cookie);
                let mut form = form.header("origin", &self.address);
                for (name, value) in &request.headers {
                    form = form.header(name, value);
                }
                form.send(request.body.as_slice())
            }
        };
        let mut answer = answer.map_err(lost)?;
        let headers = answer.headers().iter();
        let headers = headers
            .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())));
        Ok(Page {
            status: answer.status().as_u16(),
            headers: headers.collect(),
            body: answer.body_mut().read_to_vec().map_err(lost)?,
        })
    }

    fn saved(&self, person: &PersonId, record: &ExtraRef) -> Result<Option<Value>, String> {
        let answer = self
            .http
            .get(format!("{}/__test/state", self.address))
            .call();
        let text = answer.and_then(|mut answer| answer.body_mut().read_to_string());
        let text = text.map_err(|error| error.to_string())?;
        let state: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let records = state.pointer("/seed/extras").and_then(Value::as_array);
        let mut records = records.ok_or("the state has no list of records")?.iter();
        let has =
            |found: &Value, name, value| found.get(name).and_then(Value::as_str) == Some(value);
        let found = records.find(|found| {
            has(found, "family", record.family.as_str())
                && has(found, "person", person.as_str())
                && has(found, "key", record.key.as_str())
        });
        Ok(found.and_then(|found| found.get("value")).cloned())
    }
}

fn lost(error: ureq::Error) -> DialError {
    let why = error.to_string();
    match error {
        ureq::Error::ConnectionFailed | ureq::Error::HostNotFound => DialError::NotReached { why },
        ureq::Error::Io(error) if error.kind() == ErrorKind::ConnectionRefused => {
            DialError::NotReached { why }
        }
        ureq::Error::BodyExceedsLimit(_) => DialError::TooLarge,
        _ => DialError::NoAnswer { why },
    }
}

impl Observations for Router {
    fn visit<'a>(
        &'a self,
        _: &'a MachineId,
        person: &'a PersonId,
        request: &'a PageRequest,
    ) -> Answer<'a, Observation, VisitError> {
        Box::pin(async move {
            let page = self.send(person, request)?;
            // Nobody asks for them in a check.
            let operations = vec![];
            Ok(Observation { page, operations, form_id: None })
        })
    }

    fn record<'a>(
        &'a self,
        _: &'a TestWorldId,
        person: &'a PersonId,
        record: &'a ExtraRef,
    ) -> Answer<'a, Option<Value>, StoreError> {
        Box::pin(async move {
            self.saved(person, record)
                .map_err(|why| StoreError::Failed { why })
        })
    }
}

/// How the program ends without a result, and why.
type Stopped = (u8, String);
/// The check breaks a rule.
const REFUSED: u8 = 1;
/// Trouble of our own. It says nothing about the app.
const TROUBLE: u8 = 2;

fn stop<E: Display>(code: u8) -> impl Fn(E) -> Stopped {
    move |error| (code, error.to_string())
}

fn run(file: &str, address: &str) -> Result<Value, Stopped> {
    let text = std::fs::read_to_string(file).map_err(stop(TROUBLE))?;
    let document: Value = serde_json::from_str(&text).map_err(stop(REFUSED))?;
    let check: Check = serde_json::from_str(&text).map_err(stop(REFUSED))?;
    let family = FamilyId::new(FAMILY).map_err(stop(TROUBLE))?;
    // There is one app behind the address, so these names are never used.
    let world = TestWorld {
        id: TestWorldId::new("ft2").map_err(stop(TROUBLE))?,
        app: MachineId::new("app").map_err(stop(TROUBLE))?,
        database: MachineId::new("database").map_err(stop(TROUBLE))?,
        beside: None,
    };
    let runner = Runner::new(Arc::new(Router::new(address))).map_err(stop(TROUBLE))?;
    let run = pin!(runner.run(&check, Some(&family), &world));
    // Nothing in `Router` waits, so the first poll is the whole run.
    let Poll::Ready(run) = run.poll(&mut Context::from_waker(Waker::noop())) else {
        return Err((TROUBLE, "the run did not end".to_owned()));
    };
    let run = run.map_err(|error| match error {
        CheckError::BadCheck { .. } | CheckError::NotTyped { .. } => (REFUSED, error.to_string()),
        CheckError::NotBegun(_) | CheckError::Visit(_) => (TROUBLE, error.to_string()),
    })?;
    let steps = told(&document, run);
    steps.ok_or_else(|| {
        (
            TROUBLE,
            "the run has another number of steps than the check".to_owned(),
        )
    })
}

/// One entry for each step, in the order of the check.
fn told(document: &Value, run: CheckRun) -> Option<Value> {
    let mut runs = run.steps.into_iter();
    let mut told = Vec::new();
    for (scene, steps) in (1..).zip(document.get("scenes")?.as_array()?) {
        for (number, step) in (1..).zip(steps.get("steps")?.as_array()?) {
            let operation = step.as_object()?.keys().next()?;
            let mut entry = json!({"scene": scene, "step": number, "operation": operation});
            let entry_of = entry.as_object_mut()?;
            let result = match runs.next()? {
                StepRun::Passed => "passed",
                StepRun::NotReached => "not_reached",
                StepRun::Failed(failure) => {
                    entry_of.insert("failure".to_owned(), serde_json::to_value(failure).ok()?);
                    "failed"
                }
            };
            entry_of.insert("result".to_owned(), result.into());
            told.push(entry);
        }
    }
    runs.next().is_none().then(|| told.into())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let done = match arguments.as_slice() {
        [file, address] => run(file, address),
        _ => Err((
            TROUBLE,
            "usage: ft2-runner <check.json> <address of the router>".to_owned(),
        )),
    };
    match done {
        Ok(steps) => {
            println!("{steps}");
            ExitCode::SUCCESS
        }
        Err((code, why)) => {
            eprintln!("{why}");
            ExitCode::from(code)
        }
    }
}
