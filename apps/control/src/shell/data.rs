//! The class-app-v1 endpoint, authenticated before decoding any operation.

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
    pub fn new(key: Secret<String>, access: Arc<Access>) -> Self {
        Self {
            key,
            access,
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
        refused()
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
        let operation = request::operation(&request)?;
        let status = request::status(&operation);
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
    let guest = yours_access::Error::OtherForm.guest();
    json_response(
        guest.body.into_bytes(),
        StatusCode::FORBIDDEN,
        "application/json",
    )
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
