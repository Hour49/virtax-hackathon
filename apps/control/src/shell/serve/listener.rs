//! Each accepted peer has its own HTTP driver; no request is awaited by the accept loop.

use super::patient::Patient;
use super::{ANSWER_TIME, Connection, Entrance, MOST_BYTES, MOST_CONNECTIONS};
use crate::shell::site::{Site, empty};
use crate::shell::task::{Task, contain};
use http::{HeaderValue, Request, Response, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::body::{Body, Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout, timeout_at};

pub(super) struct Listener {
    stop: watch::Sender<Option<Instant>>,
    task: Task<usize>,
}

impl Listener {
    pub(super) fn start(entrance: Entrance, request_time: Duration) -> Self {
        let (stop, asked) = watch::channel(None);
        Self {
            stop,
            task: Task(tokio::spawn(listen(entrance, request_time, asked))),
        }
    }

    pub(super) fn ask_stop(&self, deadline: Instant) {
        self.stop.send_replace(Some(deadline));
    }

    pub(super) async fn finish(mut self) -> usize {
        match (&mut self.task.0).await {
            Ok(count) => count,
            Err(_) => {
                tracing::error!("listener task failed");
                0
            }
        }
    }
}

async fn listen(
    mut entrance: Entrance,
    request_time: Duration,
    mut stop: watch::Receiver<Option<Instant>>,
) -> usize {
    let mut connections = JoinSet::new();
    loop {
        // When it is full, the next one waits at the door. Silent and slow connections end by
        // themselves, so there is room again soon.
        let has_room = connections.len() < MOST_CONNECTIONS;
        tokio::select! {
            biased;
            _ = stop.changed() => break,
            _ = connections.join_next(), if !connections.is_empty() => {},
            next = entrance.door.next(), if has_room => match next {
                Ok(connection) => {
                    let site = entrance.site.clone();
                    connections.spawn(serve(connection, site, request_time, stop.clone()));
                }
                Err(_) => {
                    tracing::warn!("accept failed");
                    // Resource exhaustion must not become a hot loop. Stopping still wins.
                    tokio::select! {
                        biased;
                        _ = stop.changed() => break,
                        () = sleep(Duration::from_millis(10)) => {}
                    }
                }
            }
        }
    }
    // Closing the actual door rejects pending and future connections immediately.
    drop(entrance);
    let deadline = (*stop.borrow()).unwrap_or_else(Instant::now);
    let drain = async { while connections.join_next().await.is_some() {} };
    if timeout_at(deadline, drain).await.is_ok() {
        return 0;
    }
    // Connections without a request ended at once, and the others carry one each.
    let cut_off = connections.len();
    connections.shutdown().await;
    cut_off
}

async fn serve(
    stream: Box<dyn Connection>,
    site: Arc<dyn Site>,
    request_time: Duration,
    mut stop: watch::Receiver<Option<Instant>>,
) {
    let had_request = AtomicBool::new(false);
    let service = service_fn(|request| {
        had_request.store(true, Ordering::Relaxed);
        respond(request, site.clone(), request_time)
    });
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(request_time)
        .max_headers(64)
        .max_buf_size(32 * 1024)
        .half_close(false);
    let stream = TokioIo::new(Patient::new(stream, ANSWER_TIME));
    let connection = builder.serve_connection(stream, service);
    tokio::pin!(connection);
    tokio::select! {
        biased;
        _ = stop.changed() => {
            // `hyper` ends an idle connection now, and a busy one when its answer is sent. But it
            // would wait for the rest of a first request that has only begun.
            if had_request.load(Ordering::Relaxed) {
                connection.as_mut().graceful_shutdown();
                let _ = connection.await;
            }
        }
        _ = &mut connection => {}
    }
}

type Reply = Result<Response<Full<Bytes>>, Infallible>;

async fn respond(request: Request<Incoming>, site: Arc<dyn Site>, request_time: Duration) -> Reply {
    let answer = match receive(request, request_time).await {
        Ok(request) => match contain(async { site.answer(request).await }).await {
            Ok(answer) => answer,
            Err(_) => {
                tracing::error!("request panicked");
                empty(StatusCode::INTERNAL_SERVER_ERROR)
            }
        },
        Err(error) => closed(error.status()),
    };
    Ok(answer.map(|body| Full::new(Bytes::from(body))))
}

#[derive(Debug, thiserror::Error)]
enum ReceiveError {
    #[error("request body too large")]
    Large,
    #[error("request body timed out")]
    Slow,
    #[error("request body malformed")]
    Malformed,
}

impl ReceiveError {
    fn status(&self) -> StatusCode {
        match self {
            Self::Large => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Slow => StatusCode::REQUEST_TIMEOUT,
            Self::Malformed => StatusCode::BAD_REQUEST,
        }
    }
}

async fn receive(
    request: Request<Incoming>,
    request_time: Duration,
) -> Result<Request<Vec<u8>>, ReceiveError> {
    let (parts, mut incoming) = request.into_parts();
    if incoming
        .size_hint()
        .upper()
        .is_some_and(|size| size > MOST_BYTES as u64)
    {
        return Err(ReceiveError::Large);
    }
    let collect = async {
        let mut bytes = Vec::new();
        while let Some(frame) = incoming.frame().await {
            let frame = frame.map_err(|_| ReceiveError::Malformed)?;
            if let Ok(data) = frame.into_data() {
                if data.len() > MOST_BYTES - bytes.len() {
                    return Err(ReceiveError::Large);
                }
                bytes.extend_from_slice(&data);
            } else {
                // No operation may smuggle identity or save fields in trailers.
                return Err(ReceiveError::Malformed);
            }
        }
        Ok(Request::from_parts(parts, bytes))
    };
    timeout(request_time, collect)
        .await
        .map_err(|_| ReceiveError::Slow)?
}

fn closed(status: StatusCode) -> Response<Vec<u8>> {
    let mut answer = empty(status);
    answer
        .headers_mut()
        .insert("connection", HeaderValue::from_static("close"));
    answer
}
