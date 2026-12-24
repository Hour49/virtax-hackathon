//! Only external boundaries are replaced: Identity and control's local socket.

pub mod backend;
pub mod worker;

use std::future::{Future, poll_fn};
use std::net::{IpAddr, SocketAddr};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use doorman::{Config, Limits};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{Identity, IdentityError};
use yours_core::secret::Secret;

pub const KEY: &str = "fixture-doorman-key-must-never-be-logged";
pub const PASS: &str = "fixture-page-pass-must-never-be-logged";
pub const PERSONAL: &str = "fixture-private-pupil-message";
pub const FORM: &str = "0123456789abcdef0123456789abcdef";
pub const DEADLINE: Duration = Duration::from_secs(3);

/// Keeps Tokio runnable while real local I/O progresses. It never advances time.
/// The poll budget is a deadlock guard, not a time-based success assertion.
pub async fn drive<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    for _ in 0..100_000 {
        if let Some(output) = poll_fn(|cx| match future.as_mut().poll(cx) {
            Poll::Ready(value) => Poll::Ready(Some(value)),
            Poll::Pending => Poll::Ready(None),
        })
        .await
        {
            return output;
        }
        tokio::task::yield_now().await;
    }
    panic!("local I/O or test barrier did not finish in the scheduler budget");
}

pub async fn settle() {
    for _ in 0..64 {
        tokio::task::yield_now().await;
    }
}

pub fn machine(name: &str) -> MachineId {
    MachineId::new(name).unwrap()
}

pub struct Lookup {
    pub address: IpAddr,
    pub answer: oneshot::Sender<Result<MachineId, IdentityError>>,
}

pub struct ScriptIdentity {
    calls: mpsc::UnboundedSender<Lookup>,
    pub addresses: Mutex<Vec<IpAddr>>,
}

impl ScriptIdentity {
    pub fn new() -> (Arc<Self>, mpsc::UnboundedReceiver<Lookup>) {
        let (calls, receiver) = mpsc::unbounded_channel();
        (
            Arc::new(Self {
                calls,
                addresses: Mutex::new(Vec::new()),
            }),
            receiver,
        )
    }
}

impl Identity for ScriptIdentity {
    fn who_is(&self, address: IpAddr) -> Answer<'_, MachineId, IdentityError> {
        Box::pin(async move {
            let (answer, response) = oneshot::channel();
            self.addresses.lock().unwrap().push(address);
            self.calls.send(Lookup { address, answer }).unwrap();
            response.await.unwrap_or(Err(IdentityError::NoAnswer {
                why: "test dropped its answer".into(),
            }))
        })
    }
}

pub struct Fixture {
    pub address: SocketAddr,
    pub identity: Arc<ScriptIdentity>,
    pub calls: mpsc::UnboundedReceiver<Lookup>,
    pub control: backend::Backend,
    server: JoinHandle<Result<(), doorman::ServeError>>,
}

pub fn limits() -> Limits {
    Limits {
        header_bytes: 4096,
        body_bytes: 1024,
        response_bytes: 4096,
        per_address_connections: 2,
        total_connections: 16,
        identity_timeout: DEADLINE,
        request_timeout: DEADLINE,
        control_timeout: DEADLINE,
    }
}

impl Fixture {
    pub async fn new(mode: backend::Mode) -> Self {
        let control = backend::Backend::new(mode).await;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (identity, calls) = ScriptIdentity::new();
        let config = Config {
            control: control.address,
            key: Secret::new(KEY.to_owned()),
            limits: limits(),
        };
        let server = tokio::spawn(doorman::serve(listener, identity.clone(), config));
        let mut fixture = Self {
            address,
            identity,
            calls,
            control,
            server,
        };
        settle().await;
        fixture.running().await;
        fixture
    }

    async fn running(&mut self) {
        if self.server.is_finished() {
            panic!(
                "doorman server did not start: {:?}",
                (&mut self.server).await
            );
        }
    }

    pub async fn connect(&self) -> TcpStream {
        drive(TcpStream::connect(self.address)).await.unwrap()
    }

    pub async fn connect_from(&self, ip: &str) -> TcpStream {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind(format!("{ip}:0").parse().unwrap()).unwrap();
        drive(socket.connect(self.address)).await.unwrap()
    }

    pub async fn lookup(&mut self) -> Lookup {
        drive(async {
            tokio::select! {
                call = self.calls.recv() => call.expect("identity channel closed"),
                end = &mut self.server => panic!("doorman stopped: {end:?}"),
            }
        })
        .await
    }

    pub async fn identify(&mut self, name: &str) {
        self.lookup().await.answer.send(Ok(machine(name))).unwrap();
    }

    pub async fn request(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut client = self.connect().await;
        self.identify("fork-a").await;
        drive(client.write_all(bytes)).await.unwrap();
        self.identify("fork-a").await;
        read_all(&mut client).await
    }

    pub async fn no_forward(&self) {
        settle().await;
        assert_eq!(
            self.control.connections(),
            0,
            "refused request contacted control"
        );
        assert!(
            self.control.requests().is_empty(),
            "refused request reached control"
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.server.abort();
    }
}

pub fn get() -> Vec<u8> {
    format!("GET /v1/me HTTP/1.1\r\nHost: guest\r\nx-app-pass: {PASS}\r\n\r\n").into_bytes()
}

pub fn post(extra: &str, body: &str) -> Vec<u8> {
    format!("POST /v1/messages HTTP/1.1\r\nHost: guest\r\nx-app-pass: {PASS}\r\nx-app-form-id: {FORM}\r\nx-app-step: 1\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n{extra}\r\n{body}", body.len()).into_bytes()
}

pub async fn read_all(client: &mut TcpStream) -> Vec<u8> {
    let mut bytes = Vec::new();
    // Reset after rejecting a pipelined/malformed request is an honest refusal.
    let result = drive(client.read_to_end(&mut bytes)).await;
    if let Err(error) = result {
        assert_eq!(error.kind(), std::io::ErrorKind::ConnectionReset);
    }
    bytes
}

pub fn status(bytes: &[u8]) -> Option<u16> {
    let mut fields = std::str::from_utf8(bytes)
        .ok()?
        .lines()
        .next()?
        .split_whitespace();
    match fields.next()? {
        "HTTP/1.0" | "HTTP/1.1" => fields.next()?.parse().ok(),
        _ => None,
    }
}

pub fn refused(bytes: &[u8]) {
    assert!(
        bytes.is_empty() || matches!(status(bytes), Some(400..=599)),
        "not an honest refusal: {}",
        String::from_utf8_lossy(bytes)
    );
    assert!(!String::from_utf8_lossy(bytes).contains("200 OK"));
}
