//! Passes a request on to `control`, once, and waits for the whole answer.

use std::net::SocketAddr;

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Bytes;
use hyper::client::conn::http1;
use hyper::header::{
    CONNECTION, CONTENT_LENGTH, EXPECT, FORWARDED, HOST, HeaderName, HeaderValue,
    PROXY_AUTHENTICATE, PROXY_AUTHORIZATION, TE, TRAILER, TRANSFER_ENCODING, UPGRADE, VIA,
};
use hyper::{HeaderMap, Request, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;
use yours_core::ids::MachineId;

use crate::door::Failure;
use crate::request::Received;

const VM_ID: HeaderName = HeaderName::from_static("x-vm-id");
const KEY: HeaderName = HeaderName::from_static("x-doorman-key");
/// Control needs each of these at most once, and unchanged.
const APP: [HeaderName; 3] = [
    HeaderName::from_static("x-app-pass"),
    HeaderName::from_static("x-app-form-id"),
    HeaderName::from_static("x-app-step"),
];
/// Headers about one connection. Every connection gets its own.
const HOP: [HeaderName; 10] = [
    CONNECTION,
    CONTENT_LENGTH,
    HeaderName::from_static("keep-alive"),
    PROXY_AUTHENTICATE,
    PROXY_AUTHORIZATION,
    HeaderName::from_static("proxy-connection"),
    TE,
    TRAILER,
    TRANSFER_ENCODING,
    UPGRADE,
];

pub struct Answered {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
}

/// The request as control gets it: without anything that says who is calling, except what we know.
pub fn prepare(
    received: Received,
    machine: &MachineId,
    key: &HeaderValue,
    control: SocketAddr,
) -> Result<Request<Full<Bytes>>, Failure> {
    let mut headers = received.headers;
    if APP
        .iter()
        .any(|name| headers.get_all(name).iter().count() > 1)
    {
        return Err(Failure::Refused("an app header is there twice"));
    }
    strip_hop(&mut headers)?;
    let claims: Vec<HeaderName> = headers
        .keys()
        .filter(|name| [FORWARDED, VIA].contains(name) || name.as_str().starts_with("x-forwarded-"))
        .cloned()
        .collect();
    for name in claims {
        headers.remove(name);
    }
    // The body is here already, so nobody waits for a "go on".
    headers.remove(EXPECT);
    let unusable = |_| Failure::Refused("a value that no header can hold");
    // `insert` also removes every value that the caller gave.
    headers.insert(
        VM_ID,
        HeaderValue::from_str(machine.as_str()).map_err(unusable)?,
    );
    headers.insert(KEY, key.clone());
    headers.insert(
        HOST,
        HeaderValue::from_str(&control.to_string()).map_err(unusable)?,
    );
    headers.insert(CONNECTION, HeaderValue::from_static("close"));
    let mut request = Request::new(Full::new(received.body));
    *request.method_mut() = received.method;
    *request.uri_mut() = received.target;
    *request.headers_mut() = headers;
    Ok(request)
}

/// Also what `Connection` names. An app header there is refused: control needs it, so it can
/// neither be dropped nor passed on.
fn strip_hop(headers: &mut HeaderMap) -> Result<(), Failure> {
    let mut named = Vec::new();
    for value in headers.get_all(CONNECTION) {
        for name in value.as_bytes().split(|byte| *byte == b',') {
            let name = name.trim_ascii();
            if !name.is_empty() {
                let name = HeaderName::from_bytes(name)
                    .map_err(|_| Failure::Refused("a broken Connection header"))?;
                named.push(name);
            }
        }
    }
    if APP.iter().any(|name| named.contains(name)) {
        return Err(Failure::Refused("Connection names an app header"));
    }
    for name in named.iter().chain(&HOP) {
        headers.remove(name);
    }
    Ok(())
}

/// One try only: control may have saved something before a failure.
pub async fn send(
    control: SocketAddr,
    request: Request<Full<Bytes>>,
    limit: usize,
) -> Result<Answered, Failure> {
    let stream = TcpStream::connect(control)
        .await
        .map_err(|_| Failure::NoAnswer("control is not there"))?;
    let (mut sender, connection) = http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|_| Failure::NoAnswer("control is not there"))?;
    let exchange = async {
        let answer = sender
            .send_request(request)
            .await
            .map_err(|_| Failure::NoAnswer("control hung up"))?;
        let (mut head, body) = answer.into_parts();
        // Without one of these, an answer that was cut off would look whole.
        if !head.headers.contains_key(CONTENT_LENGTH)
            && !head.headers.contains_key(TRANSFER_ENCODING)
            && !without_body(head.status)
        {
            return Err(Failure::NoAnswer("control's answer has no clear end"));
        }
        let body = Limited::new(body, limit)
            .collect()
            .await
            .map_err(|_| Failure::NoAnswer("control's answer was cut off or too large"))?
            .to_bytes();
        strip_hop(&mut head.headers)
            .map_err(|_| Failure::NoAnswer("control's answer has broken headers"))?;
        Ok(Answered {
            status: head.status,
            headers: head.headers,
            body,
        })
    };
    crate::with_connection(connection, exchange).await
}

/// These end with their headers, and have no length.
pub fn without_body(status: StatusCode) -> bool {
    status == StatusCode::NO_CONTENT || status == StatusCode::NOT_MODIFIED
}

#[cfg(test)]
mod tests;
