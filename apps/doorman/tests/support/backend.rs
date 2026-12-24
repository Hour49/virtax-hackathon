use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::task::JoinSet;

use super::{KEY, PERSONAL};

#[derive(Clone, Copy)]
pub enum Mode {
    Ok,
    Status(u16),
    Down,
    Slow,
    Disconnect,
    Truncate,
    SlowBody,
    Oversized,
}

#[derive(Clone, Debug)]
pub struct Captured {
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Captured {
    pub fn values(&self, name: &str) -> Vec<&str> {
        self.headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
            .collect()
    }
}

pub struct Backend {
    pub address: SocketAddr,
    _port: Option<TcpSocket>,
    accepted: Arc<AtomicUsize>,
    records: Arc<Mutex<Vec<Captured>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Backend {
    pub async fn new(mode: Mode) -> Self {
        let socket = TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let address = socket.local_addr().unwrap();
        // Down: nobody listens, but the port stays ours, so that no other test gets it.
        let (listener, port) = if matches!(mode, Mode::Down) {
            (None, Some(socket))
        } else {
            (Some(socket.listen(128).unwrap()), None)
        };
        let accepted = Arc::new(AtomicUsize::new(0));
        let records = Arc::new(Mutex::new(Vec::new()));
        let (count, saved) = (accepted.clone(), records.clone());
        let task = tokio::spawn(async move {
            let Some(listener) = listener else {
                return std::future::pending().await;
            };
            let mut children = JoinSet::new();
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                count.fetch_add(1, Ordering::SeqCst);
                children.spawn(handle(stream, mode, saved.clone()));
                while children.try_join_next().is_some() {}
            }
        });
        Self {
            address,
            _port: port,
            accepted,
            records,
            task,
        }
    }

    pub fn connections(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }
    pub fn requests(&self) -> Vec<Captured> {
        self.records.lock().unwrap().clone()
    }

    pub async fn received(&self, count: usize) {
        super::drive(async {
            while self.requests().len() < count {
                tokio::task::yield_now().await;
            }
        })
        .await;
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A permissive observer, deliberately not the doorman's HTTP parser.
/// It can record extra headers and multiple requests if a broken proxy emits them.
async fn capture(stream: &mut TcpStream) -> Option<Captured> {
    let mut block = Vec::new();
    while !block.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        match stream.read(&mut byte).await {
            Ok(0) | Err(_) => return None,
            Ok(_) => block.extend(byte),
        }
        assert!(block.len() <= 65536, "backend observer header guard");
    }
    let text = String::from_utf8(block).unwrap();
    let mut lines = text.split("\r\n");
    let target = lines.next().unwrap().to_owned();
    let headers: Vec<_> = lines
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (key, value) = line.split_once(':').unwrap();
            (key.to_ascii_lowercase(), value.trim().to_owned())
        })
        .collect();
    let mut request = Captured {
        target,
        headers,
        body: Vec::new(),
    };
    if request
        .values("transfer-encoding")
        .iter()
        .any(|value| value.eq_ignore_ascii_case("chunked"))
    {
        request.body = read_chunks(stream).await;
    } else if let Some(length) = request.values("content-length").first() {
        let size: usize = length.parse().unwrap();
        assert!(size <= 2 * 1024 * 1024, "backend observer body guard");
        request.body.resize(size, 0);
        stream.read_exact(&mut request.body).await.ok()?;
    }
    Some(request)
}

async fn read_chunks(stream: &mut TcpStream) -> Vec<u8> {
    let mut body = Vec::new();
    loop {
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            line.push(stream.read_u8().await.unwrap());
        }
        let size = usize::from_str_radix(String::from_utf8(line).unwrap().trim(), 16).unwrap();
        if size == 0 {
            let mut end = [0; 2];
            stream.read_exact(&mut end).await.unwrap();
            assert_eq!(end, *b"\r\n");
            return body;
        }
        assert!(body.len() + size < 2 * 1024 * 1024);
        let mut chunk = vec![0; size + 2];
        stream.read_exact(&mut chunk).await.unwrap();
        body.extend_from_slice(&chunk[..size]);
    }
}

async fn handle(mut stream: TcpStream, mode: Mode, saved: Arc<Mutex<Vec<Captured>>>) {
    while let Some(request) = capture(&mut stream).await {
        let authenticated = request.values("x-doorman-key") == [KEY];
        saved.lock().unwrap().push(request);
        if !authenticated {
            let _ = stream
                .write_all(
                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await;
            return;
        }
        match mode {
            Mode::Down | Mode::Disconnect => return,
            Mode::Slow => std::future::pending::<()>().await,
            Mode::Truncate | Mode::SlowBody => {
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\npartial")
                    .await;
                if matches!(mode, Mode::SlowBody) {
                    std::future::pending::<()>().await;
                }
                return;
            }
            Mode::Ok | Mode::Status(_) | Mode::Oversized => {
                let code = if let Mode::Status(code) = mode {
                    code
                } else {
                    200
                };
                let body = if matches!(mode, Mode::Oversized) {
                    "x".repeat(4097)
                } else {
                    PERSONAL.into()
                };
                let response = format!(
                    "HTTP/1.1 {code} Test\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                if stream.write_all(response.as_bytes()).await.is_err() {
                    return;
                }
            }
        }
    }
}
