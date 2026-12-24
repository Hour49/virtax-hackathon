//! How long the worker takes to say who is calling, measured in the doorman's place: `who_is.sh`
//! installs this as the host service. It asks all the time and writes one line for each round:
//!
//!     TIME LAG STAND_IN WORKER ANSWER
//!
//! LAG is how much later than asked a short sleep ended: the wait for a processor. STAND_IN is the
//! same question to a thread in here that answers at once. So what WORKER takes longer than STAND_IN
//! is the worker's. TIME is in ms, the others in µs.
#![allow(clippy::unwrap_used)]

use std::convert::Infallible;
use std::net::IpAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use doorman::WorkerIdentity;
use http_body_util::StreamBody;
use hyper::body::{Bytes, Frame, Incoming};
use hyper::{HeaderMap, Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::net::UnixListener;
use yours_core::ports::guest::{Identity, IdentityError};

/// A name without a file: the program has no folder that it may write to.
const STAND_IN: &str = "\0who-is-stand-in";
const PAUSE: Duration = Duration::from_millis(5);
const PATIENCE: Duration = Duration::from_secs(20);

/// The answer "machine a", as the worker would send it.
async fn answer(
    _: Request<Incoming>,
) -> Result<Response<impl hyper::body::Body<Data = Bytes, Error = Infallible>>, Infallible> {
    let status = HeaderMap::from_iter([("grpc-status".parse().unwrap(), "0".parse().unwrap())]);
    let frames = [
        Frame::data(Bytes::from_static(&[0, 0, 0, 0, 3, 10, 1, b'a'])),
        Frame::trailers(status),
    ];
    let body = StreamBody::new(tokio_stream::iter(frames.map(Ok)));
    Ok(Response::builder()
        .header("content-type", "application/grpc")
        .body(body)
        .unwrap())
}

#[tokio::main(flavor = "current_thread")]
async fn stand_in(ready: std::sync::mpsc::Sender<()>) {
    let listener = UnixListener::bind(STAND_IN).unwrap();
    ready.send(()).unwrap();
    loop {
        let (stream, _) = listener.accept().await.unwrap();
        tokio::spawn(
            hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                .serve_connection(TokioIo::new(stream), hyper::service::service_fn(answer)),
        );
    }
}

async fn timed(identity: &WorkerIdentity, address: IpAddr) -> (u128, &'static str) {
    let start = Instant::now();
    let answer = identity.who_is(address).await;
    let took = start.elapsed().as_micros();
    let answer = match answer {
        Ok(_) => "machine",
        Err(IdentityError::Nobody) => "nobody",
        Err(IdentityError::NoAnswer { .. }) => "no-answer",
    };
    (took, answer)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let worker = std::env::args()
        .filter_map(|argument| argument.strip_prefix("--worker=").map(PathBuf::from))
        .next_back()
        .unwrap();
    let address = std::env::var("WHO").unwrap().parse().unwrap();
    let (ready, is_ready) = std::sync::mpsc::channel();
    std::thread::spawn(move || stand_in(ready));
    is_ready.recv().unwrap();
    let worker = WorkerIdentity::new(worker, PATIENCE);
    let reference = WorkerIdentity::new(STAND_IN.into(), PATIENCE);
    loop {
        let asleep = Instant::now();
        tokio::time::sleep(PAUSE).await;
        let lag = asleep.elapsed().saturating_sub(PAUSE).as_micros();
        let (stand_in, said) = timed(&reference, address).await;
        assert_eq!(said, "machine");
        let (took, said) = timed(&worker, address).await;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        eprintln!("{} {lag} {stand_in} {took} {said}", now.as_millis());
    }
}
