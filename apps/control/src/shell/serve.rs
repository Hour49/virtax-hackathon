//! Independent, bounded HTTP listeners and one deadline for draining the process.

mod listener;
mod patient;

use super::settings::Limits;
use super::site::Site;
use super::work::{Background, Work, WorkState};
use listener::Listener;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::time::Instant;

pub const MOST_BYTES: usize = 1 << 20;
/// For each listener. A connection carries one request at a time, so this is also the most requests
/// that run or wait at once, each with at most `MOST_BYTES`.
pub const MOST_CONNECTIONS: usize = 256;
/// How long a visitor may take for one answer, once the server has to wait for them. Starting value:
/// 5 MiB need about 0.7 Mbit/s.
pub const ANSWER_TIME: Duration = Duration::from_secs(60);

pub trait Connection: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Connection for T {}

pub type NextConnection<'a> =
    Pin<Box<dyn Future<Output = io::Result<Box<dyn Connection>>> + Send + 'a>>;

pub trait Door: Send {
    /// A failed accept concerns one peer. Keep serving the others.
    fn next(&mut self) -> NextConnection<'_>;
}

impl Door for TcpListener {
    fn next(&mut self) -> NextConnection<'_> {
        Box::pin(async {
            let (stream, _) = self.accept().await?;
            Ok(Box::new(stream) as Box<dyn Connection>)
        })
    }
}

pub struct Entrance {
    pub door: Box<dyn Door>,
    pub site: Arc<dyn Site>,
}

pub struct Shell {
    public: Listener,
    data: Listener,
    background: Background,
    limits: Limits,
}

/// One entrance alone, while the program gets ready.
pub struct Waiting(Listener);

impl Waiting {
    pub fn start(entrance: Entrance, limits: Limits) -> Self {
        Self(Listener::start(entrance, limits.request_time))
    }

    /// Answers that have begun are sent, within a moment.
    pub async fn stop(self) {
        self.0.ask_stop(Instant::now() + Duration::from_secs(1));
        self.0.finish().await;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CutOff {
    /// Also those whose answer was not sent completely.
    pub requests: usize,
    pub work: Vec<&'static str>,
}

impl Shell {
    pub fn start(
        public: Entrance,
        data: Entrance,
        work: Vec<Arc<dyn Work>>,
        limits: Limits,
    ) -> Self {
        Self {
            public: Listener::start(public, limits.request_time),
            data: Listener::start(data, limits.request_time),
            background: Background::start(work, limits.restarts),
            limits,
        }
    }

    pub fn work(&self) -> Vec<(&'static str, WorkState)> {
        self.background.states()
    }

    pub async fn stop(self) -> CutOff {
        let deadline = Instant::now() + self.limits.stop_time;
        self.background.ask_stop();
        self.public.ask_stop(deadline);
        let public = self.public.finish().await;
        // A page may still be saving until the public listener has drained.
        self.data.ask_stop(deadline);
        let data = self.data.finish().await;
        let work = self.background.finish(deadline).await;
        CutOff {
            requests: public + data,
            work,
        }
    }
}
