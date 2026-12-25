//! Accepts connections and takes each through the same steps: who is it, read the whole request,
//! who is it now, pass it on.

use std::collections::HashMap;
use std::convert::Infallible;
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hyper::StatusCode;
use hyper::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderMap, HeaderValue};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout, timeout_at};
use yours_core::ids::MachineId;
use yours_core::ports::guest::{Identity, IdentityError};

use crate::control::{Answered, prepare, send, without_body};
use crate::request::read;
use crate::{Config, Limits, ServeError};

/// The worker adds what we write to a file that it never cuts, and a machine can be refused as
/// often as it likes. So a line says how many came before it, and the next one waits this long.
const BETWEEN_LINES: Duration = Duration::from_secs(10);
/// After a failure to accept that is not about one connection, such as too many open files.
const BEFORE_NEXT_ACCEPT: Duration = Duration::from_millis(100);

/// Why a request got no answer of control's. The text is ours and never holds anything of the
/// request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Control never heard of the request.
    Refused(&'static str),
    /// Control never heard of it either, but nobody said no: the worker did not say in time who is calling.
    NotSaid,
    /// Control may have done what was asked.
    NoAnswer(&'static str),
    /// The same, because time ran out.
    Late,
}

pub struct Door {
    identity: Arc<dyn Identity>,
    control: SocketAddr,
    key: HeaderValue,
    limits: Limits,
    log: Mutex<Log>,
}

#[derive(Default)]
struct Log {
    last_line: Option<Instant>,
    unsaid: u64,
}

impl Door {
    pub fn new(identity: Arc<dyn Identity>, config: Config) -> Result<Self, ServeError> {
        let mut key = HeaderValue::from_str(config.key.expose())
            .map_err(|_| ServeError::Configuration("the key cannot be sent in a header"))?;
        if key.is_empty() {
            return Err(ServeError::Configuration("the key is empty"));
        }
        key.set_sensitive(true);
        Ok(Self {
            identity,
            control: config.control,
            key,
            limits: config.limits,
            log: Mutex::default(),
        })
    }

    /// One request, one answer, and the connection is closed.
    async fn serve(&self, mut stream: impl AsyncRead + AsyncWrite + Unpin, address: IpAddr) {
        let end = Instant::now() + self.limits.request_timeout;
        let answer = self.answer(&mut stream, address).await;
        let failed = answer.is_err();
        let answer = answer.unwrap_or_else(|failure| {
            self.report(address, failure);
            failure.into()
        });
        // A machine that does not take its answer loses it.
        let _ = timeout(self.limits.request_timeout, write(&mut stream, &answer)).await;
        if failed {
            let _ = timeout_at(end, self.rest(stream)).await;
        }
    }

    /// Reads what is left of a request that was refused before it was all here, until the machine
    /// hangs up. If we hung up first, the machine could get a broken connection in place of our answer,
    /// and would not know whether something was saved.
    async fn rest(&self, stream: impl AsyncRead + Unpin) {
        let most = self.limits.header_bytes + self.limits.body_bytes;
        let mut stream = stream.take(u64::try_from(most).unwrap_or(u64::MAX));
        let _ = tokio::io::copy(&mut stream, &mut tokio::io::sink()).await;
    }

    async fn answer(
        &self,
        stream: impl AsyncRead + Unpin,
        address: IpAddr,
    ) -> Result<Answered, Failure> {
        let mut patience = self.limits.identity_timeout;
        let caller = self.who_is(address, &mut patience).await?;
        let received = timeout(
            self.limits.request_timeout,
            read(BufReader::new(stream), &self.limits),
        )
        .await
        .map_err(|_| Failure::Refused("the request took too long"))??;
        // The address may have gone to another machine while the request came in.
        if self.who_is(address, &mut patience).await? != caller {
            return Err(Failure::Refused("the address changed its machine"));
        }
        let request = prepare(received, &caller, &self.key, self.control)?;
        timeout(
            self.limits.control_timeout,
            send(self.control, request, self.limits.response_bytes),
        )
        .await
        .map_err(|_| Failure::Late)?
    }

    /// Asked anew every time. The answer is never kept, because addresses are used again.
    /// It takes its time out of `patience`.
    async fn who_is(&self, address: IpAddr, patience: &mut Duration) -> Result<MachineId, Failure> {
        let start = Instant::now();
        let said = timeout(*patience, self.identity.who_is(address)).await;
        *patience = patience.saturating_sub(start.elapsed());
        match said {
            Ok(Ok(machine)) => Ok(machine),
            Ok(Err(IdentityError::Nobody)) => Err(Failure::Refused("no machine has this address")),
            // Its reason stays out of the log on purpose: it could hold what the worker said.
            Ok(Err(IdentityError::NoAnswer { .. })) => {
                Err(Failure::Refused("the worker did not say who is calling"))
            }
            Err(_) => Err(Failure::NotSaid),
        }
    }

    fn report(&self, address: IpAddr, failure: Failure) {
        let mut log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        if log
            .last_line
            .is_some_and(|last| last.elapsed() < BETWEEN_LINES)
        {
            log.unsaid = log.unsaid.saturating_add(1);
            return;
        }
        let (what, why) = match failure {
            Failure::Refused(why) => ("refused", why),
            Failure::NotSaid => ("refused", "the worker took too long"),
            Failure::NoAnswer(why) => ("no answer", why),
            Failure::Late => ("no answer", "control took too long"),
        };
        tracing::warn!(%address, why, unsaid_before = log.unsaid, "{what}");
        *log = Log {
            last_line: Some(Instant::now()),
            unsaid: 0,
        };
    }
}

/// Runs until it is dropped, and its connections end with it.
pub async fn accept(listener: TcpListener, door: Arc<Door>) -> Infallible {
    let mut connections = JoinSet::new();
    let mut open: HashMap<tokio::task::Id, IpAddr> = HashMap::new();
    loop {
        tokio::select! {
            biased;
            Some(ended) = connections.join_next_with_id() => {
                let id = ended.map_or_else(|error| error.id(), |(id, ())| id);
                open.remove(&id);
            }
            accepted = listener.accept() => match accepted {
                Ok((stream, peer)) => {
                    let address = peer.ip();
                    let of_this_address = open.values().filter(|other| **other == address).count();
                    if open.len() >= door.limits.total_connections {
                        door.report(address, Failure::Refused("too many connections in all"));
                    } else if of_this_address >= door.limits.per_address_connections {
                        door.report(address, Failure::Refused("too many connections of one address"));
                    } else {
                        let door = door.clone();
                        let task = connections.spawn(async move { door.serve(stream, address).await });
                        open.insert(task.id(), address);
                    }
                }
                // The caller hung up while it waited.
                Err(error) if matches!(
                    error.kind(),
                    ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset
                ) => {}
                Err(error) => {
                    tracing::error!(kind = %error.kind(), "could not accept a connection");
                    tokio::time::sleep(BEFORE_NEXT_ACCEPT).await;
                }
            },
        }
    }
}

/// A refusal always looks the same (contracts/class-app-v1). When control may have acted, or when we were
/// too slow to know who is calling, the app must not read "refused", so that answer has no body.
impl From<Failure> for Answered {
    fn from(failure: Failure) -> Self {
        let (status, body) = match failure {
            Failure::Refused(_) => (StatusCode::FORBIDDEN, r#"{"error":"refused"}"#),
            Failure::NoAnswer(_) => (StatusCode::BAD_GATEWAY, ""),
            Failure::NotSaid | Failure::Late => (StatusCode::GATEWAY_TIMEOUT, ""),
        };
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        Self {
            status,
            headers,
            body: body.into(),
        }
    }
}

async fn write(mut stream: impl AsyncWrite + Unpin, answer: &Answered) -> std::io::Result<()> {
    let mut bytes = format!("HTTP/1.1 {}\r\nconnection: close\r\n", answer.status).into_bytes();
    if !without_body(answer.status) {
        bytes.extend(format!("content-length: {}\r\n", answer.body.len()).bytes());
    }
    for (name, value) in &answer.headers {
        bytes.extend([name.as_str().as_bytes(), b": ", value.as_bytes(), b"\r\n"].concat());
    }
    bytes.extend(b"\r\n");
    bytes.extend(&answer.body);
    stream.write_all(&bytes).await?;
    stream.shutdown().await
}

#[cfg(test)]
mod tests;
