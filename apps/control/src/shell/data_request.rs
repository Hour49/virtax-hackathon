//! Decode the HTTP envelope into the shared contract types. Unknown inputs fail closed.

use super::data::{Error, one};
use http::{Method, Request, StatusCode};
use serde::Deserialize;
use std::collections::BTreeMap;
use yours_access::Operation;
use yours_core::formats::class_app_v1::{ExtraRef, ExtraValue, Read, Write};
use yours_core::ids::{FormId, SaveStep};

pub(super) fn operation(request: &Request<Vec<u8>>) -> Result<Operation, Error> {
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
        Ok(Operation::Read(read(request)?))
    } else {
        let step = one(request.headers(), "x-app-step").ok_or(Error::Headers)?;
        let step: u16 = decimal(step)?.try_into().map_err(|_| Error::Headers)?;
        let step = SaveStep::try_from(step).map_err(|_| Error::Headers)?;
        let form = FormId::new(one(request.headers(), "x-app-form-id").ok_or(Error::Headers)?)
            .map_err(|_| Error::Headers)?;
        Ok(Operation::Save {
            step,
            form,
            write: write(request)?,
        })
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

fn read(request: &Request<Vec<u8>>) -> Result<Read, Error> {
    let mut fields = query(request)?;
    let read = match request.uri().path() {
        "/v1/me" => Read::Me,
        "/v1/assignments" => Read::Assignments {
            class: filter(&mut fields, "class")?,
        },
        "/v1/submissions" => Read::Submissions {
            assignment: fields
                .remove("assignment")
                .map(|s| decimal(s)?.try_into().map_err(|_| Error::Operation))
                .transpose()?,
            pupil: filter(&mut fields, "pupil")?,
        },
        "/v1/messages" => Read::Messages {
            about_pupil: filter(&mut fields, "about_pupil")?,
        },
        path => Read::Extra(extra(path)?),
    };
    if !fields.is_empty() {
        return Err(Error::Operation);
    }
    Ok(read)
}

fn extra(path: &str) -> Result<ExtraRef, Error> {
    let path = path.strip_prefix("/v1/extras/").ok_or(Error::Operation)?;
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

fn write(request: &Request<Vec<u8>>) -> Result<Write, Error> {
    if request.uri().query().is_some() {
        return Err(Error::Operation);
    }
    let path = request.uri().path();
    match (request.method(), path) {
        (&Method::POST, "/v1/assignments") => Ok(Write::CreateAssignment(body(request)?)),
        (&Method::POST, "/v1/submissions") => Ok(Write::CreateSubmission(body(request)?)),
        (&Method::POST, "/v1/messages") => Ok(Write::CreateMessage(body(request)?)),
        (&Method::PUT, path) => Ok(Write::PutExtra(extra(path)?, body::<Put>(request)?.value)),
        (&Method::DELETE, path) if request.body().is_empty() => {
            Ok(Write::DeleteExtra(extra(path)?))
        }
        _ => Err(Error::Operation),
    }
}

pub(super) fn status(operation: &Operation) -> StatusCode {
    match operation {
        Operation::Read(_)
        | Operation::ReadV2(_)
        | Operation::SaveV2 { .. }
        | Operation::Save {
            write: Write::PutExtra(..),
            ..
        } => StatusCode::OK,
        Operation::Save {
            write: Write::DeleteExtra(_),
            ..
        } => StatusCode::NO_CONTENT,
        Operation::Save {
            write: Write::CreateAssignment(_) | Write::CreateSubmission(_) | Write::CreateMessage(_),
            ..
        } => StatusCode::CREATED,
    }
}
