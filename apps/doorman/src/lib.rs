//! The doorman: every machine can reach it, and it says to `control` which machine is calling.
//! docs/specs/02-data-service.md, "The two parts", has the rules.

mod control;
mod door;
mod request;
mod whois;

use std::future::{Future, pending};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use yours_core::ports::guest::Identity;
use yours_core::secret::Secret;

pub use whois::WorkerIdentity;

/// Local control endpoint and the key shared only with control.
#[derive(Debug, Clone)]
pub struct Config {
    pub control: SocketAddr,
    pub key: Secret<String>,
    pub limits: Limits,
}

/// Bounds include idle connections and the whole response, before success is sent.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub header_bytes: usize,
    pub body_bytes: usize,
    pub response_bytes: usize,
    pub per_address_connections: usize,
    pub total_connections: usize,
    /// For the two lookups of a request together.
    pub identity_timeout: Duration,
    /// For reading the whole request, and again for writing the answer.
    pub request_timeout: Duration,
    /// For control's whole answer, with the connection to it.
    pub control_timeout: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("invalid doorman configuration: {0}")]
    Configuration(&'static str),
    #[error("cannot listen: {0}")]
    Listener(#[source] std::io::Error),
}

/// Owns the listener and its connection tasks. Dropping this future cancels them.
/// Each accepted connection resolves Identity twice and serves one request.
pub async fn serve(
    listener: TcpListener,
    identity: Arc<dyn Identity>,
    config: Config,
) -> Result<(), ServeError> {
    let door = door::Door::new(identity, config)?;
    match door::accept(listener, Arc::new(door)).await {}
}

/// hyper's connections work only while something waits for them. When one ends first, the answer
/// or its failure is still there to be read.
async fn with_connection<T>(connection: impl Future, exchange: impl Future<Output = T>) -> T {
    let driven = async {
        connection.await;
        pending().await
    };
    tokio::select! {
        biased;
        answer = exchange => answer,
        never = driven => never,
    }
}
