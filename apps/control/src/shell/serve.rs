//! The two listeners, and the clean stop of everything.

use super::NOT_BUILT;
use super::settings::Limits;
use super::site::Site;
use super::work::{Work, WorkState};
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;

/// The largest body of a request (`contracts/class-app-v1`). A larger one gets a 413 and no site
/// sees it.
pub const MOST_BYTES: usize = 1 << 20;

/// One open connection.
pub trait Connection: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Connection for T {}

pub type NextConnection<'a> =
    Pin<Box<dyn Future<Output = io::Result<Box<dyn Connection>>> + Send + 'a>>;

/// Where connections come from: a socket, or the memory of a test.
pub trait Door: Send {
    /// An error is about one connection. The door stays open.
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

/// A listener and what answers there. HTTP/1.1.
pub struct Entrance {
    pub door: Box<dyn Door>,
    pub site: Arc<dyn Site>,
}

/// Everything that runs.
pub struct Shell {
    _private: (),
}

/// What did not end by itself in time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CutOff {
    /// Requests on both listeners.
    pub requests: usize,
    pub work: Vec<&'static str>,
}

impl Shell {
    /// Needs a tokio runtime. A body that has not arrived after `Limits::request_time` gets a 408,
    /// however slowly it goes on.
    pub fn start(
        _public: Entrance,
        _data: Entrance,
        _work: Vec<Arc<dyn Work>>,
        _limits: Limits,
    ) -> Self {
        Self { _private: () }
    }

    /// What `Background::states` says.
    pub fn work(&self) -> Vec<(&'static str, WorkState)> {
        Vec::new()
    }

    /// Takes no new request from now on, and asks the work to stop. The data endpoint stays open
    /// until the last page is over: a running page still has to save. After `Limits::stop_time` the
    /// rest is dropped.
    pub async fn stop(self) -> CutOff {
        CutOff {
            requests: 0,
            work: vec![NOT_BUILT],
        }
    }
}
