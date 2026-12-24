//! A real HTTP/2 gRPC peer on a Unix socket, using the pinned official messages.
//! Malformed envelopes deliberately bypass tonic's otherwise helpful encoder.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use http_body_util::{BodyExt, StreamBody, combinators::BoxBody};
use hyper::body::{Bytes, Frame, Incoming};
use hyper::{HeaderMap, Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use prost::Message;
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinSet;
use tonic::transport::{Channel, Endpoint};
use virtax_cluster_proto::{Placed, WhoIsRequest, hosted_client::HostedClient};

static NEXT: AtomicUsize = AtomicUsize::new(0);
type Body = BoxBody<Bytes, Infallible>;

#[derive(Clone)]
pub enum Reply {
    Machine(String),
    Status(u16),
    Malformed(Vec<u8>),
    Http(u16),
    MissingStatus,
    WrongContentType,
    Stall,
    Disconnect,
}

pub struct WorkerSocket {
    pub path: PathBuf,
    pub requests: Arc<Mutex<Vec<(String, String)>>>,
    task: tokio::task::JoinHandle<()>,
}

impl WorkerSocket {
    pub async fn new(replies: Vec<Reply>) -> Self {
        let serial = NEXT.fetch_add(1, Ordering::SeqCst);
        let path = PathBuf::from(format!(
            "/tmp/vx-doorman-{}-{serial}.sock",
            std::process::id()
        ));
        let listener = UnixListener::bind(&path).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let records = requests.clone();
        let replies = Arc::new(Mutex::new(VecDeque::from(replies)));
        let task = tokio::spawn(async move {
            let mut children = JoinSet::new();
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let (records, replies) = (records.clone(), replies.clone());
                let service = hyper::service::service_fn(move |request| {
                    respond(request, records.clone(), replies.clone())
                });
                children.spawn(async move {
                    let _ = hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
                while children.try_join_next().is_some() {}
            }
        });
        Self {
            path,
            requests,
            task,
        }
    }

    pub async fn received(&self, count: usize) {
        super::drive(async {
            while self.requests.lock().unwrap().len() < count {
                tokio::task::yield_now().await;
            }
        })
        .await;
    }

    /// Accepts the transport, but never sends the HTTP/2 handshake.
    pub async fn unresponsive() -> Self {
        let serial = NEXT.fetch_add(1, Ordering::SeqCst);
        let path = PathBuf::from(format!(
            "/tmp/vx-doorman-{}-{serial}.sock",
            std::process::id()
        ));
        let listener = UnixListener::bind(&path).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let records = requests.clone();
        let task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            stream.readable().await.unwrap();
            records
                .lock()
                .unwrap()
                .push(("handshake".into(), String::new()));
            std::future::pending::<()>().await;
            drop(stream);
        });
        Self {
            path,
            requests,
            task,
        }
    }

    /// Independent, official decoder used only to check the stand-in itself.
    pub async fn reference_client(&self) -> HostedClient<Channel> {
        let path = self.path.clone();
        let connector = tower::service_fn(move |_| {
            let path = path.clone();
            async move { UnixStream::connect(path).await.map(TokioIo::new) }
        });
        let channel =
            super::drive(Endpoint::from_static("http://worker").connect_with_connector(connector))
                .await
                .unwrap();
        HostedClient::new(channel)
    }
}

impl Drop for WorkerSocket {
    fn drop(&mut self) {
        self.task.abort();
        std::fs::remove_file(&self.path).unwrap();
    }
}

pub fn envelope(id: &str) -> Vec<u8> {
    let message = Placed {
        id: id.into(),
        name: "test machine".into(),
        ..Placed::default()
    }
    .encode_to_vec();
    let mut bytes = vec![0];
    bytes.extend(u32::try_from(message.len()).unwrap().to_be_bytes());
    bytes.extend(message);
    bytes
}

async fn respond(
    request: Request<Incoming>,
    records: Arc<Mutex<Vec<(String, String)>>>,
    replies: Arc<Mutex<VecDeque<Reply>>>,
) -> Result<Response<Body>, std::io::Error> {
    let path = request.uri().path().to_owned();
    assert_eq!(request.method(), hyper::Method::POST);
    let bytes = request.into_body().collect().await.unwrap().to_bytes();
    assert!(bytes.len() >= 5);
    assert_eq!(bytes[0], 0);
    let declared = u32::from_be_bytes(bytes[1..5].try_into().unwrap()) as usize;
    assert_eq!(declared, bytes.len() - 5);
    let asked = WhoIsRequest::decode(&bytes[5..]).unwrap();
    records.lock().unwrap().push((path, asked.address));
    let reply = replies
        .lock()
        .unwrap()
        .pop_front()
        .expect("unexpected extra WhoIs call");
    if matches!(reply, Reply::Stall) {
        std::future::pending::<()>().await;
    }
    if matches!(reply, Reply::Disconnect) {
        return Err(std::io::Error::other("test worker drops the response"));
    }
    Ok(response(reply))
}

fn response(reply: Reply) -> Response<Body> {
    let mut builder = Response::builder().header("content-type", "application/grpc");
    let mut trailers = HeaderMap::new();
    let mut frames = Vec::new();
    let code = if let Reply::Status(code) = reply {
        code
    } else {
        0
    };
    if !matches!(reply, Reply::MissingStatus) {
        trailers.insert("grpc-status", code.to_string().parse().unwrap());
    }
    match reply {
        Reply::Machine(id) => frames.push(Frame::data(Bytes::from(envelope(&id)))),
        Reply::Malformed(bytes) => frames.push(Frame::data(Bytes::from(bytes))),
        Reply::MissingStatus | Reply::WrongContentType => {
            frames.push(Frame::data(Bytes::from(envelope("fork-a"))));
            if matches!(reply, Reply::WrongContentType) {
                builder = Response::builder().header("content-type", "text/plain");
            }
        }
        Reply::Http(code) => builder = builder.status(code),
        Reply::Status(_) | Reply::Stall | Reply::Disconnect => {}
    }
    if !trailers.is_empty() {
        frames.push(Frame::trailers(trailers));
    }
    let frames = frames.into_iter().map(Ok::<_, Infallible>);
    builder
        .body(StreamBody::new(tokio_stream::iter(frames)).boxed())
        .unwrap()
}
