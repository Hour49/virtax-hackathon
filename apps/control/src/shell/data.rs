//! The address for data: of the class app, or of an app package. Each request is authenticated before decoding any
//! operation.

use super::data_request as request;
use super::refusals::Refusals;
use super::site::{Answered, NoAnswer, Site};
use hmac::{Hmac, KeyInit, Mac};
use http::request::Parts;
use http::{HeaderMap, HeaderValue, Request, Response, StatusCode};
use sha2::Sha256;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;
use yours_access::{Access, Output};
use yours_core::app::Contracts;
use yours_core::ids::MachineId;
use yours_core::ports::live::Saved;
use yours_core::secret::Secret;

pub const KEY_HEADER: &str = "x-doorman-key";
pub const MACHINE_HEADER: &str = "x-vm-id";
const MOST_OUTPUT: usize = 5 << 20;
/// For a read, in all (starting value). The doorman waits 2 seconds, and we have to give up first: otherwise
/// nobody learns what the read waited for.
const READ_TIME: Duration = Duration::from_millis(1500);

pub struct DataEndpoint {
    key: Secret<String>,
    access: Arc<Access>,
    /// The contract of the package. Without it, the addresses are those of the class app.
    app: Option<Contracts>,
    refusals: Refusals,
}

/// These reasons contain no request text, tokens, or store error messages.
#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error("doorman authentication failed")]
    Key,
    #[error("invalid machine header")]
    Machine,
    #[error("invalid pass header")]
    Pass,
    #[error("invalid operation")]
    Operation,
    #[error("invalid operation headers")]
    Headers,
    #[error("invalid body")]
    Body,
    #[error("answer exceeds the limit")]
    TooLarge,
    #[error("answer cannot be encoded")]
    Output,
    #[error(transparent)]
    NoAnswer(#[from] NoAnswer),
    #[error(transparent)]
    Access(#[from] yours_access::Error),
}

impl DataEndpoint {
    /// `app`: the same contracts as those of the store, and `None` for the class app. Nobody can leave it out: then the
    /// app of a package would be refused everything. Whoever has the `Parts` of the wiring takes `Parts::data_endpoint`.
    pub fn new(key: Secret<String>, access: Arc<Access>, app: Option<Contracts>) -> Self {
        Self {
            key,
            access,
            app,
            refusals: Refusals::default(),
        }
    }

    fn authenticate(&self, headers: &HeaderMap) -> Result<(), Error> {
        let supplied = one(headers, KEY_HEADER).ok_or(Error::Key)?;
        // Fixed-size tags let the library compare the entire keys in constant time, including
        // unequal-length inputs. Never compare the secret strings with ordinary equality.
        let mut supplied_mac = Hmac::<Sha256>::new_from_slice(b"control doorman key comparison v1")
            .map_err(|_| Error::Key)?;
        let mut expected_mac = supplied_mac.clone();
        expected_mac.update(self.key.expose().as_bytes());
        supplied_mac.update(supplied.as_bytes());
        supplied_mac
            .verify_slice(&expected_mac.finalize().into_bytes())
            .map_err(|_| Error::Key)
    }

    fn refuse(&self, machine: Option<&MachineId>, error: &Error) -> Response<Vec<u8>> {
        // The answer is the same refusal, whatever becomes of the line. A panic has its own line already.
        let say = || self.refusals.say(machine, error, self.access.now());
        let _ = catch_unwind(AssertUnwindSafe(say));
        if let Error::Access(error) = error {
            said(error)
        } else {
            refused()
        }
    }

    /// For the log. Without the right key, the name is only a claim.
    fn known_machine(&self, headers: &HeaderMap) -> Option<MachineId> {
        self.authenticate(headers).ok()?;
        machine(headers).ok()
    }

    async fn execute(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, Error> {
        self.authenticate(request.headers())?;
        let machine = machine(request.headers())?;
        let pass = one(request.headers(), "x-app-pass").ok_or(Error::Pass)?;
        if pass.is_empty() || pass.len() > 4096 || !pass.is_ascii() {
            return Err(Error::Pass);
        }
        let pass = Secret::new(pass.to_owned());
        let operation = request::operation(&request, self.app.as_ref())?;
        let status = request::status(&operation, self.app.as_ref());
        // Begins with its first look, as `execute_within` wants it.
        let time_is_up = Box::pin(async { tokio::time::sleep(READ_TIME).await });
        let output = self
            .access
            .execute_within(&machine, Some(&pass), &operation, time_is_up)
            .await?;
        answer(output, status)
    }
}

impl Site for DataEndpoint {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let machine = self.known_machine(request.headers());
            match self.execute(request).await {
                Ok(answer) => answer,
                // It has its line in the log already.
                Err(Error::Access(yours_access::Error::TookTooLong)) => refused(),
                Err(error) => self.refuse(machine.as_ref(), &error),
            }
        })
    }

    /// Without the key, nobody gets us to read a body.
    fn before_the_body(&self, head: &Parts) -> Option<Response<Vec<u8>>> {
        let error = self.authenticate(&head.headers).err()?;
        Some(self.refuse(None, &error))
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        self.refuse(self.known_machine(&head.headers).as_ref(), &why.into())
    }
}

fn machine(headers: &HeaderMap) -> Result<MachineId, Error> {
    let name = one(headers, MACHINE_HEADER).ok_or(Error::Machine)?;
    MachineId::new(name).map_err(|_| Error::Machine)
}

pub(super) fn one<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn json_response(
    body: Vec<u8>,
    status: StatusCode,
    content_type: &'static str,
) -> Response<Vec<u8>> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert("content-type", HeaderValue::from_static(content_type));
    response
        .headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    response
}

fn refused() -> Response<Vec<u8>> {
    said(&yours_access::Error::OtherForm)
}

/// What a machine hears: the one refusal, or that somebody else has changed the row.
fn said(error: &yours_access::Error) -> Response<Vec<u8>> {
    let guest = error.guest();
    let status = StatusCode::from_u16(guest.status).unwrap_or(StatusCode::FORBIDDEN);
    json_response(guest.body.into_bytes(), status, "application/json")
}

fn answer(output: Output, status: StatusCode) -> Result<Response<Vec<u8>>, Error> {
    let value = match output {
        Output::Read(value) | Output::Saved(Saved::Now(value) | Saved::Before(value)) => value,
    };
    let body = if status == StatusCode::NO_CONTENT {
        Vec::new()
    } else {
        serde_json::to_vec(&value).map_err(|_| Error::Output)?
    };
    if body.len() > MOST_OUTPUT {
        return Err(Error::TooLarge);
    }
    Ok(json_response(
        body,
        status,
        "application/json; charset=utf-8",
    ))
}

/// An app package at the real address, with the fakes behind it.
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use yours_access::ActivePage;
    use yours_core::ids::FormId;
    use yours_core::ports::ledger::Ledger;
    use yours_core::ports::live::ReleaseState;
    use yours_core::serves::World;
    use yours_testkit::build::Visitor;
    use yours_testkit::ledger::FakeLedger;
    use yours_testkit::live::FakeLive;
    use yours_testkit::system::FakeClock;
    use yours_testkit::{club, run};

    const KEY: &str = "the key of the doorman";

    /// One page of this person with one request, and what the app hears.
    fn ask(live: &Arc<FakeLive>, who: &str, line: (&str, &str), body: &Value) -> (u16, Value) {
        let visitor = Visitor::new(who).sends(&format!("{line:?}{body}"));
        let ledger = Arc::new(FakeLedger::default());
        run(ledger.save_machine(&visitor.machine())).unwrap();
        let clock = Arc::new(FakeClock::new(visitor.now));
        let key = Secret::new([5; 32]);
        let access = Access::new(key, clock, ledger, live.clone(), vec![]);
        let access = Arc::new(access.with_app(live.clone()));
        let form = "b".repeat(32);
        let page = ActivePage {
            pass: visitor.pass(),
            world: World::Live,
            may_write: true,
            form: Some(FormId::new(form.as_str()).unwrap()),
            fixed_time: None,
        };
        let wire = access.open(page).unwrap();
        let contracts = Some(club::contracts());
        let door = DataEndpoint::new(Secret::new(KEY.to_owned()), access, contracts);
        let (method, address) = line;
        let mut request = Request::builder()
            .method(method)
            .uri(address)
            .header(KEY_HEADER, KEY)
            .header(MACHINE_HEADER, "machine-1")
            .header("x-app-pass", wire.expose());
        let mut bytes = Vec::new();
        if method != "GET" {
            request = request
                .header("x-app-step", "1")
                .header("x-app-form-id", form)
                .header("content-type", "application/json; charset=utf-8");
            bytes = body.to_string().into_bytes();
        }
        let answer = run(async { Ok::<_, ()>(door.answer(request.body(bytes).unwrap()).await) });
        let answer = answer.unwrap();
        let told = serde_json::from_slice(answer.body()).unwrap_or_default();
        (answer.status().as_u16(), told)
    }

    fn club_live() -> Arc<FakeLive> {
        let live = FakeLive::default();
        let release = Visitor::new("ada").release;
        live.add_app(World::Live, club::contracts(), &club::data(), release);
        Arc::new(live)
    }

    #[test]
    fn a_package_has_the_addresses_of_its_contract_and_one_answer_of_its_own() {
        let live = club_live();
        let refused = (403, json!({ "error": "refused" }));
        let none = Value::Null;
        let (status, me) = ask(&live, "cy", ("GET", "/v1/me.get"), &none);
        assert_eq!((status, &me["groups"][1]["role"]), (200, &json!("player")));
        let (_, games) = ask(&live, "bo", ("GET", "/v1/games.list?state=planned"), &none);
        assert_eq!(games["items"].as_array().unwrap().len(), 2);

        let move_it = ("POST", "/v1/games.state");
        let moved = json!({ "id": 1, "from": "played", "state": "lost" });
        assert_eq!(ask(&live, "bo", move_it, &moved).0, 200);
        let late = json!({ "id": 1, "from": "played", "state": "planned" });
        let changed = (409, json!({ "error": "changed" }));
        assert_eq!(ask(&live, "ada", move_it, &late), changed);
        // Without the right, nobody learns that it has changed.
        assert_eq!(ask(&live, "cy", move_it, &late), refused);
        let entry = json!({ "text": "Tired." });
        assert_eq!(
            ask(&live, "bo", ("POST", "/v1/diary.create"), &entry).0,
            201
        );

        for line in [
            ("GET", "/v2/me.get"),
            ("GET", "/v1/me"),
            ("GET", "/v1/assignments"),
            ("GET", "/v1/games.list?title=x"),
            ("GET", "/v1/me.get?x=1"),
            ("GET", "/v1/diary.create"),
            ("POST", "/v1/games.list"),
            ("PUT", "/v1/games.state"),
        ] {
            assert_eq!(ask(&live, "ada", line, &moved), refused, "{line:?}");
        }
        let more = json!({ "text": "Tired.", "author": "ada" });
        assert_eq!(
            ask(&live, "bo", ("POST", "/v1/diary.create"), &more),
            refused
        );
    }

    /// An old version goes on with `/v1/` while the new app says `/v2/`.
    #[test]
    fn both_contracts_of_a_package_have_their_addresses_after_the_change() {
        let live = club_live();
        run(live.migrate(&World::Live, &[club::change()])).unwrap();
        let none = Value::Null;
        for (address, field, status) in [
            ("/v1/games.list?referee=bo", "referee", 200),
            ("/v2/games.list?judge=bo", "judge", 200),
            ("/v1/games.list?judge=bo", "", 403),
            ("/v2/games.list?referee=bo", "", 403),
            ("/v3/games.list", "", 403),
            ("/v1/cups.list", "", 403),
            ("/v2/cups.list", "", 200),
        ] {
            let (is, answer) = ask(&live, "ada", ("GET", address), &none);
            assert_eq!(is, status, "{address}");
            if !field.is_empty() {
                assert_eq!(answer["items"][0][field]["id"], "bo", "{address}");
            }
        }
        let cup = json!({ "name": "Cup" });
        let made = ask(&live, "ada", ("POST", "/v2/cups.create"), &cup);
        assert_eq!((made.0, &made.1["name"]), (201, &json!("Cup")));
    }

    #[test]
    fn a_small_record_of_a_package_has_one_address() {
        let club = club::contracts();
        let is_known = |address: &str| {
            let request = Request::builder().uri(address).body(Vec::new()).unwrap();
            request::operation(&request, Some(&club)).is_ok()
        };
        assert!(is_known("/v1/extras/family-steps/one"));
        for other in ["/v1//extras", "/v1extras", "//v1/extras", "/v1/extras/"] {
            assert!(!is_known(&format!("{other}/family-steps/one")), "{other}");
        }
    }
}
