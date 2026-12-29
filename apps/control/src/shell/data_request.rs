//! Decode the HTTP envelope into the shared contract types. Unknown inputs fail closed.
//!
//! With an app package, the addresses are those of its contract (spec 10), and those of the class app are unknown.

use super::data::{Error, one};
use http::{Method, Request, StatusCode};
use serde::Deserialize;
use std::collections::BTreeMap;
use yours_access::Operation;
use yours_core::app::{AppRead, AppWrite, Contract, Contracts, Does};
use yours_core::formats::class_app_v1::{ExtraRef, ExtraValue, Read, Write};
use yours_core::formats::class_app_v2;
use yours_core::formats::release::{ContractName, ContractVersion, OperationName};
use yours_core::ids::{FormId, SaveStep};

/// The first part of the address.
#[derive(Clone, Copy)]
enum ClassApp {
    V1,
    V2,
}

/// The contract, and the address in it, which begins with a slash like all that we have.
fn class_app(path: &str) -> Result<(ClassApp, &str), Error> {
    let contracts = [("/v1", ClassApp::V1), ("/v2", ClassApp::V2)];
    let mut found = contracts
        .into_iter()
        .filter_map(|(name, contract)| Some((contract, path.strip_prefix(name)?)));
    found.next().ok_or(Error::Operation)
}

/// `app`: the contracts of the package. `None`: the class app.
pub(super) fn operation(
    request: &Request<Vec<u8>>,
    app: Option<&Contracts>,
) -> Result<Operation, Error> {
    if request.uri().authority().is_some() || request.uri().scheme().is_some() {
        return Err(Error::Operation);
    }
    if request.method() == Method::GET {
        if !request.body().is_empty()
            || request.headers().contains_key("x-app-step")
            || request.headers().contains_key("x-app-form-id")
        {
            return Err(Error::Headers);
        }
        if let Some(app) = app {
            let (app, path) = in_app(request, app)?;
            let read = app_read(request, app, path)?;
            let contract = app_name(app)?;
            return Ok(Operation::ReadApp { contract, read });
        }
        let (contract, path) = class_app(request.uri().path())?;
        // The questions are the same in both.
        let read = read(request, path)?;
        Ok(match contract {
            ClassApp::V1 => Operation::Read(read),
            ClassApp::V2 => Operation::ReadV2(read),
        })
    } else {
        let step = one(request.headers(), "x-app-step").ok_or(Error::Headers)?;
        let step: u16 = decimal(step)?.try_into().map_err(|_| Error::Headers)?;
        let step = SaveStep::try_from(step).map_err(|_| Error::Headers)?;
        let form = FormId::new(one(request.headers(), "x-app-form-id").ok_or(Error::Headers)?)
            .map_err(|_| Error::Headers)?;
        if request.uri().query().is_some() {
            return Err(Error::Operation);
        }
        if let Some(app) = app {
            let (app, path) = in_app(request, app)?;
            return Ok(Operation::SaveApp {
                contract: app_name(app)?,
                step,
                form,
                write: app_write(request, app, path)?,
            });
        }
        let (contract, path) = class_app(request.uri().path())?;
        Ok(match contract {
            ClassApp::V1 => Operation::Save {
                step,
                form,
                write: write(request, path)?,
            },
            ClassApp::V2 => Operation::SaveV2 {
                step,
                form,
                write: write_v2(request, path)?,
            },
        })
    }
}

fn app_name(app: &Contract) -> Result<ContractName, Error> {
    ContractName::new(app.name()).map_err(|_| Error::Operation)
}

/// The contract with the number in the address, and what stands behind it: `/v1/` and then this.
fn in_app<'a>(
    request: &'a Request<Vec<u8>>,
    app: &'a Contracts,
) -> Result<(&'a Contract, &'a str), Error> {
    let path = request.uri().path().strip_prefix("/v");
    let (number, path) = path
        .and_then(|path| path.split_once('/'))
        .ok_or(Error::Operation)?;
    let number = ContractVersion::try_from(decimal(number)?).map_err(|_| Error::Operation)?;
    let contract = app.numbered(number).ok_or(Error::Operation)?;
    Ok((contract, path))
}

fn app_read(request: &Request<Vec<u8>>, app: &Contract, path: &str) -> Result<AppRead, Error> {
    let filters = query(request)?;
    if path.contains('/') || path == "me.get" {
        if !filters.is_empty() {
            return Err(Error::Operation);
        }
        return match path {
            "me.get" => Ok(AppRead::Me),
            path => Ok(AppRead::Extra(extra_of_app(path)?)),
        };
    }
    let name = OperationName::new(path).map_err(|_| Error::Operation)?;
    app.ask_read(name, &filters).map_err(|_| Error::Operation)
}

fn app_write(request: &Request<Vec<u8>>, app: &Contract, path: &str) -> Result<AppWrite, Error> {
    match *request.method() {
        Method::PUT => Ok(AppWrite::PutExtra(
            extra_of_app(path)?,
            body::<Put>(request)?.value,
        )),
        Method::DELETE if request.body().is_empty() => {
            Ok(AppWrite::DeleteExtra(extra_of_app(path)?))
        }
        Method::POST => {
            let name = OperationName::new(path).map_err(|_| Error::Operation)?;
            app.ask_write(name, body(request)?).map_err(|_| Error::Body)
        }
        _ => Err(Error::Operation),
    }
}

fn decimal(text: &str) -> Result<u64, Error> {
    if text.starts_with('0') || text.is_empty() || !text.bytes().all(|c| c.is_ascii_digit()) {
        return Err(Error::Operation);
    }
    text.parse().map_err(|_| Error::Operation)
}

fn query(request: &Request<Vec<u8>>) -> Result<BTreeMap<&str, &str>, Error> {
    let mut fields = BTreeMap::new();
    if let Some(query) = request.uri().query() {
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').ok_or(Error::Operation)?;
            if key.is_empty() || value.is_empty() || fields.insert(key, value).is_some() {
                return Err(Error::Operation);
            }
        }
    }
    Ok(fields)
}

fn filter<T: TryFrom<String>>(
    fields: &mut BTreeMap<&str, &str>,
    key: &str,
) -> Result<Option<T>, Error> {
    fields
        .remove(key)
        .map(|s| T::try_from(s.to_owned()).map_err(|_| Error::Operation))
        .transpose()
}

fn read(request: &Request<Vec<u8>>, path: &str) -> Result<Read, Error> {
    let mut fields = query(request)?;
    let read = match path {
        "/me" => Read::Me,
        "/assignments" => Read::Assignments {
            class: filter(&mut fields, "class")?,
        },
        "/submissions" => Read::Submissions {
            assignment: fields
                .remove("assignment")
                .map(|s| decimal(s)?.try_into().map_err(|_| Error::Operation))
                .transpose()?,
            pupil: filter(&mut fields, "pupil")?,
        },
        "/messages" => Read::Messages {
            about_pupil: filter(&mut fields, "about_pupil")?,
        },
        path => Read::Extra(extra(path)?),
    };
    if !fields.is_empty() {
        return Err(Error::Operation);
    }
    Ok(read)
}

/// `path` begins with a slash, as all addresses of the class app do here.
fn extra(path: &str) -> Result<ExtraRef, Error> {
    extra_of_app(path.strip_prefix('/').ok_or(Error::Operation)?)
}

/// `path` is what stands behind `/v1/`.
fn extra_of_app(path: &str) -> Result<ExtraRef, Error> {
    let path = path.strip_prefix("extras/").ok_or(Error::Operation)?;
    let (family, key) = path.split_once('/').ok_or(Error::Operation)?;
    Ok(ExtraRef {
        family: family.to_owned().try_into().map_err(|_| Error::Operation)?,
        key: key.to_owned().try_into().map_err(|_| Error::Operation)?,
    })
}

fn body<T: serde::de::DeserializeOwned>(request: &Request<Vec<u8>>) -> Result<T, Error> {
    if one(request.headers(), "content-type") != Some("application/json; charset=utf-8") {
        return Err(Error::Headers);
    }
    serde_json::from_slice(request.body()).map_err(|_| Error::Body)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Put {
    value: ExtraValue,
}

fn write(request: &Request<Vec<u8>>, path: &str) -> Result<Write, Error> {
    match (request.method(), path) {
        (&Method::POST, "/assignments") => Ok(Write::CreateAssignment(body(request)?)),
        (&Method::POST, "/submissions") => Ok(Write::CreateSubmission(body(request)?)),
        (&Method::POST, "/messages") => Ok(Write::CreateMessage(body(request)?)),
        (&Method::PUT, path) => Ok(Write::PutExtra(extra(path)?, body::<Put>(request)?.value)),
        (&Method::DELETE, path) if request.body().is_empty() => {
            Ok(Write::DeleteExtra(extra(path)?))
        }
        _ => Err(Error::Operation),
    }
}

fn write_v2(request: &Request<Vec<u8>>, path: &str) -> Result<class_app_v2::Write, Error> {
    use class_app_v2::Write;
    match (request.method(), path) {
        (&Method::POST, "/assignments") => Ok(Write::ScheduleAssignment(body(request)?)),
        (&Method::POST, "/submissions") => Ok(Write::CreateSubmission(body(request)?)),
        (&Method::POST, "/messages") => Ok(Write::CreateMessage(body(request)?)),
        (&Method::PUT, path) => Ok(Write::PutExtra(extra(path)?, body::<Put>(request)?.value)),
        (&Method::DELETE, path) if request.body().is_empty() => {
            Ok(Write::DeleteExtra(extra(path)?))
        }
        _ => Err(Error::Operation),
    }
}

pub(super) fn status(operation: &Operation, app: Option<&Contracts>) -> StatusCode {
    use class_app_v2::Write as WriteV2;
    match operation {
        Operation::SaveApp {
            contract, write, ..
        } => match write {
            AppWrite::Change(asked) => {
                let write = app.and_then(|app| app.named(contract)?.write(asked));
                let is_new = write.is_some_and(|write| write.does == Does::Insert);
                if is_new {
                    StatusCode::CREATED
                } else {
                    StatusCode::OK
                }
            }
            AppWrite::PutExtra(..) => StatusCode::OK,
            AppWrite::DeleteExtra(_) => StatusCode::NO_CONTENT,
        },
        Operation::ReadApp { .. }
        | Operation::Read(_)
        | Operation::ReadV2(_)
        | Operation::Save {
            write: Write::PutExtra(..),
            ..
        }
        | Operation::SaveV2 {
            write: WriteV2::PutExtra(..),
            ..
        } => StatusCode::OK,
        Operation::Save {
            write: Write::DeleteExtra(_),
            ..
        }
        | Operation::SaveV2 {
            write: WriteV2::DeleteExtra(_),
            ..
        } => StatusCode::NO_CONTENT,
        Operation::Save {
            write: Write::CreateAssignment(_) | Write::CreateSubmission(_) | Write::CreateMessage(_),
            ..
        }
        | Operation::SaveV2 {
            write:
                WriteV2::ScheduleAssignment(_)
                | WriteV2::CreateSubmission(_)
                | WriteV2::CreateMessage(_),
            ..
        } => StatusCode::CREATED,
    }
}
