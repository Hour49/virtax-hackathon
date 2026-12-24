//! Asks the worker which machine has an address: `WhoIs` of virtax 0.1.19's `hosted.proto`.
//!
//! **Why the gRPC frames are written here,** although `virtax-cluster-proto` has the messages and a client: the
//! doorman has to stay small, because changing it changes the worker (docs/ARCHITECTURE.md, D3). It asks this one
//! question. The crate has the types of the whole cluster and needs tonic with its server parts. In the tests, a
//! stand-in for the worker reads our question and writes its answer with the messages of the crate.

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::client::conn::http2;
use hyper::header::{CONTENT_TYPE, HeaderValue, TE};
use hyper::http::response::Parts;
use hyper::{HeaderMap, Request, StatusCode};
use hyper_util::rt::{TokioExecutor, TokioIo};
use prost::Message;
use tokio::net::UnixStream;
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{Identity, IdentityError};

const WHO_IS: &str = "http://worker/virtax.cluster.Hosted/WhoIs";
const GRPC: HeaderValue = HeaderValue::from_static("application/grpc");
/// A byte that says "not compressed", and four with the length of the message.
const FRAME_HEAD: usize = 5;

#[derive(Clone, PartialEq, Message)]
struct WhoIsRequest {
    #[prost(string, tag = "1")]
    address: String,
}

/// The first field of virtax's `Placed`. The others are skipped.
#[derive(Clone, PartialEq, Message)]
struct Placed {
    #[prost(string, tag = "1")]
    id: String,
}

/// Identity adapter for the worker's hosted.proto service over its Unix socket.
pub struct WorkerIdentity {
    socket: PathBuf,
    timeout: Duration,
}

impl WorkerIdentity {
    /// Construction is lazy: an absent worker must fail a lookup, not serve stale data.
    pub fn new(socket: PathBuf, timeout: Duration) -> Self {
        Self { socket, timeout }
    }
}

impl Identity for WorkerIdentity {
    fn who_is(&self, address: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        Box::pin(async move {
            tokio::time::timeout(self.timeout, ask(&self.socket, address))
                .await
                .unwrap_or_else(|_| Err(no_answer("the worker took too long")))
        })
    }
}

fn no_answer(why: &str) -> IdentityError {
    IdentityError::NoAnswer { why: why.into() }
}

/// Every question has a connection of its own, so an answer can only belong to this question.
async fn ask(socket: &Path, address: IpAddr) -> Result<MachineId, IdentityError> {
    let failed = |_| no_answer("the call to the worker failed");
    let stream = UnixStream::connect(socket)
        .await
        .map_err(|_| no_answer("the worker's socket is not there"))?;
    let (mut worker, connection) = http2::handshake(TokioExecutor::new(), TokioIo::new(stream))
        .await
        .map_err(failed)?;
    let exchange = async {
        let answer = worker
            .send_request(question(address)?)
            .await
            .map_err(failed)?;
        let (head, body) = answer.into_parts();
        let body = body.collect().await.map_err(failed)?;
        // An answer without a message may have its status in the head.
        let status = body.trailers().unwrap_or(&head.headers).clone();
        machine(&head, &status, &body.to_bytes())
    };
    crate::with_connection(connection, exchange).await
}

fn question(address: IpAddr) -> Result<Request<Full<Bytes>>, IdentityError> {
    let message = WhoIsRequest {
        address: address.to_string(),
    }
    .encode_to_vec();
    let length = u32::try_from(message.len()).map_err(|_| no_answer("the question is too long"))?;
    let frame = [&[0], length.to_be_bytes().as_slice(), &message].concat();
    Request::post(WHO_IS)
        .header(CONTENT_TYPE, GRPC)
        .header(TE, "trailers")
        .body(Full::from(frame))
        .map_err(|_| no_answer("the question could not be written"))
}

/// A success with exactly one message, not compressed, that holds a valid machine ID.
fn machine(head: &Parts, status: &HeaderMap, frame: &[u8]) -> Result<MachineId, IdentityError> {
    if head.status != StatusCode::OK || head.headers.get(CONTENT_TYPE) != Some(&GRPC) {
        return Err(no_answer("the worker's answer is not gRPC"));
    }
    match status.get("grpc-status").map(HeaderValue::as_bytes) {
        Some(b"0") => {}
        Some(b"5") => return Err(IdentityError::Nobody),
        Some(_) => return Err(no_answer("the worker reports a failure")),
        None => return Err(no_answer("the worker's answer has no status")),
    }
    let broken = || no_answer("the worker's answer is broken");
    let (start, message) = frame.split_at_checked(FRAME_HEAD).ok_or_else(broken)?;
    let length = u32::try_from(message.len()).map_err(|_| broken())?;
    if start != [&[0], length.to_be_bytes().as_slice()].concat() {
        return Err(broken());
    }
    let placed = Placed::decode(message).map_err(|_| broken())?;
    MachineId::new(placed.id).map_err(|_| broken())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio::net::UnixListener;

    /// Otherwise a hostile machine could pile up open sockets while the worker hangs.
    #[tokio::test]
    async fn a_question_that_took_too_long_leaves_no_connection_behind() {
        let path = std::env::temp_dir().join(format!("doorman-late-{}.sock", std::process::id()));
        let worker = UnixListener::bind(&path).unwrap();
        let identity = WorkerIdentity::new(path.clone(), Duration::from_millis(1));
        let guard = Duration::from_secs(10);
        let asked = identity.who_is("192.0.2.1".parse().unwrap());
        let asked = tokio::time::timeout(guard, asked).await.unwrap();
        assert!(matches!(asked, Err(IdentityError::NoAnswer { .. })));
        let (mut stream, _) = worker.accept().await.unwrap();
        std::fs::remove_file(path).unwrap();
        // Ends only when the other side has closed its socket.
        let mut sent = Vec::new();
        let ended = stream.read_to_end(&mut sent);
        let ended = tokio::time::timeout(guard, ended).await;
        assert!(ended.is_ok(), "the socket is still open");
    }
    /// A failure that still names a machine is a failure.
    #[test]
    fn a_failure_is_believed_over_the_message_next_to_it() {
        let frame = [&[0, 0, 0, 0, 8, 10, 6], b"fork-a".as_slice()].concat();
        let ask = |http: u16, grpc: &'static str| {
            let answer = hyper::Response::builder()
                .status(http)
                .header(CONTENT_TYPE, GRPC);
            let (head, ()) = answer.body(()).unwrap().into_parts();
            let status = HeaderMap::from_iter([(
                "grpc-status".parse().unwrap(),
                HeaderValue::from_static(grpc),
            )]);
            machine(&head, &status, &frame)
        };
        assert_eq!(ask(200, "0"), Ok(MachineId::new("fork-a").unwrap()));
        assert!(matches!(ask(503, "0"), Err(IdentityError::NoAnswer { .. })));
        assert!(matches!(
            ask(200, "14"),
            Err(IdentityError::NoAnswer { .. })
        ));
        assert_eq!(ask(200, "5"), Err(IdentityError::Nobody));
    }
}
