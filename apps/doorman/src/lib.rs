//! The doorman's implementation boundary. Acceptance tests precede its builder.
//! No request is handled until `serve` and `WorkerIdentity::who_is` are built.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{Identity, IdentityError};
use yours_core::secret::Secret;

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
    pub identity_timeout: Duration,
    pub request_timeout: Duration,
    pub control_timeout: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("doorman is not built yet")]
    NotBuiltYet,
    #[error("invalid doorman configuration: {0}")]
    Configuration(&'static str),
    #[error("listener failed")]
    Listener(#[source] std::io::Error),
}

/// Owns the listener and its connection tasks. Dropping this future cancels them.
/// Each accepted connection resolves Identity twice and serves one request.
pub async fn serve(
    _listener: TcpListener,
    _identity: Arc<dyn Identity>,
    _config: Config,
) -> Result<(), ServeError> {
    Err(ServeError::NotBuiltYet)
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
    fn who_is(&self, _address: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        let _ = (&self.socket, self.timeout);
        Box::pin(async {
            Err(IdentityError::NoAnswer {
                why: "WhoIs client is not built yet".into(),
            })
        })
    }
}
