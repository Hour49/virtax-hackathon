//! One HTTP/1 request per connection. Hyper parses framing; collection bounds bytes and time.

use super::{OurPage, Router, headers};
use http::{Request, Response};
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout_at};

#[derive(Debug, thiserror::Error)]
enum ReadError {
    #[error("the browser request exceeds the byte limit")]
    TooLarge,
    #[error("the browser request did not finish in time")]
    Timeout,
    #[error("invalid or incomplete HTTP body")]
    Body,
}

impl Router {
    /// Dropping the server aborts its owned connection tasks and their request guards.
    pub async fn serve(self: Arc<Self>, listener: TcpListener) -> std::io::Result<()> {
        let slots = Arc::new(Semaphore::new(256));
        let mut connections = JoinSet::new();
        loop {
            let (socket, _) = listener.accept().await?;
            while connections.try_join_next().is_some() {}
            let Ok(slot) = slots.clone().try_acquire_owned() else {
                continue;
            };
            let router = self.clone();
            connections.spawn(async move {
                let _slot = slot;
                let deadline = Instant::now() + router.settings.request_time;
                let service = service_fn(|request| router.receive(request, deadline));
                let mut builder = http1::Builder::new();
                builder
                    .keep_alive(false)
                    .half_close(false)
                    .auto_date_header(false)
                    .max_headers(64)
                    .max_buf_size(headers::HEADER_BYTES)
                    .timer(TokioTimer::new())
                    .header_read_timeout(router.settings.request_time);
                let _ = builder
                    .serve_connection(TokioIo::new(socket), service)
                    .await;
            });
        }
    }

    async fn receive(
        &self,
        request: Request<Incoming>,
        deadline: Instant,
    ) -> Result<Response<Full<Bytes>>, Infallible> {
        let (parts, mut body) = request.into_parts();
        let too_large = parts
            .headers
            .get("content-length")
            .and_then(|value| value.to_str().ok())
            .and_then(|length| length.parse::<u64>().ok())
            .is_some_and(|length| length > self.settings.request_bytes as u64);
        let read = if too_large {
            Err(ReadError::TooLarge)
        } else {
            timeout_at(deadline, read_body(&mut body, self.settings.request_bytes))
                .await
                .map_err(|_| ReadError::Timeout)
                .and_then(|read| read)
        };
        let response = match read {
            Ok(bytes) => self.answer(Request::from_parts(parts, bytes)).await,
            Err(error) => {
                let page = match error {
                    ReadError::TooLarge => OurPage::TooLarge,
                    ReadError::Timeout | ReadError::Body => OurPage::Refused,
                };
                self.protect(self.our_page(page), None)
            }
        };
        Ok(response.map(|bytes| Full::new(Bytes::from(bytes))))
    }
}

async fn read_body(body: &mut Incoming, limit: usize) -> Result<Vec<u8>, ReadError> {
    let mut bytes = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| ReadError::Body)?;
        if let Ok(data) = frame.into_data() {
            if data.len() > limit.saturating_sub(bytes.len()) {
                return Err(ReadError::TooLarge);
            }
            bytes.extend_from_slice(&data);
        }
    }
    Ok(bytes)
}
