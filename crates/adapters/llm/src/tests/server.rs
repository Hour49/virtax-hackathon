//! Plays the service on this computer. It writes down every request and does what the test says.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

/// An answer as the docs show it: the thinking comes first, a field can be null, and there are more
/// fields than we need.
pub const WHOLE: &str = concat!(
    r#"{"id":"msg_1","type":"message","role":"assistant","model":"a-model","content":["#,
    r#"{"type":"thinking","thinking":"","signature":"c2ln"},{"type":"text","text":"the code"}],"#,
    r#""stop_reason":"end_turn","stop_sequence":null,"stop_details":null,"#,
    r#""usage":{"input_tokens":412,"output_tokens":95,"cache_creation_input_tokens":null,"#,
    r#""cache_read_input_tokens":0,"service_tier":"standard"}}"#,
);

#[derive(Debug, Clone)]
pub struct Request {
    /// The first line and the headers.
    pub head: String,
    pub body: String,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.head.lines().filter_map(|line| line.split_once(": "));
        let found = headers.find(|(key, _)| key.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value)
    }
}

/// What the service does with a request.
#[derive(Clone)]
pub enum Act {
    /// Sends these bytes and ends the connection.
    Send(Vec<u8>),
    /// The same, but not before so many requests have arrived.
    SendAfter(usize, Vec<u8>),
    /// Sends these bytes and then nothing, for as long as the client waits.
    Hold(Vec<u8>),
    /// Sends 64 MiB of blanks, if the client takes them.
    Flood,
}

/// Each reply ends its connection, so that no request can meet the leftovers of another one. Every
/// header in `headers` ends with a line break.
pub fn http(status: u16, headers: &str, body: &str) -> Vec<u8> {
    let length = body.len();
    let fixed = "content-type: application/json\r\nrequest-id: req_1\r\nconnection: close\r\n";
    format!("HTTP/1.1 {status} \r\n{fixed}{headers}content-length: {length}\r\n\r\n{body}").into()
}

pub fn send(status: u16, headers: &str, body: &str) -> Act {
    Act::Send(http(status, headers, body))
}

pub fn whole() -> Act {
    send(200, "", WHOLE)
}

/// An error as the docs show it.
pub fn error(status: u16, kind: &str, message: &str) -> Act {
    let message = serde_json::to_string(message).unwrap();
    let error = format!(r#"{{"type":"{kind}","message":{message}}}"#);
    let body = format!(r#"{{"type":"error","error":{error},"request_id":"req_1"}}"#);
    send(status, "", &body)
}

/// The service has no time now. `headers` can say when it will.
pub fn busy(status: u16, headers: &str) -> Act {
    let error = r#"{"type":"overloaded_error","message":"Overloaded"}"#;
    let body = format!(r#"{{"type":"error","error":{error},"request_id":"req_1"}}"#);
    send(status, headers, &body)
}

/// Gets the number of the request, counted from 1, and the request.
type Script = dyn Fn(usize, &Request) -> Act + Send + Sync;

#[derive(Clone)]
pub struct Server {
    /// Scheme and host.
    pub address: String,
    script: Arc<Script>,
    requests: watch::Sender<Vec<Request>>,
    drained: Arc<AtomicBool>,
}

impl Server {
    pub async fn start(script: Arc<Script>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = Self {
            address: format!("http://{}", listener.local_addr().unwrap()),
            script,
            requests: watch::Sender::new(Vec::new()),
            drained: Arc::default(),
        };
        let serving = server.clone();
        tokio::spawn(async move {
            loop {
                let (socket, _) = listener.accept().await.unwrap();
                let server = serving.clone();
                // An error here means that the client went away.
                tokio::spawn(async move { server.serve(BufReader::new(socket)).await });
            }
        });
        server
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.borrow().clone()
    }

    /// Waits until so many requests have arrived.
    pub async fn got(&self, count: usize) {
        let mut requests = self.requests.subscribe();
        let _ = requests.wait_for(|all| all.len() >= count).await;
    }

    /// Somebody read a flood to its end.
    pub fn is_drained(&self) -> bool {
        self.drained.load(Ordering::SeqCst)
    }

    /// One request, and its connection ends.
    async fn serve(&self, mut socket: BufReader<TcpStream>) -> io::Result<()> {
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            if socket.read_line(&mut head).await? == 0 {
                return Ok(());
            }
        }
        let mut request = Request {
            head,
            body: String::new(),
        };
        let length = request.header("content-length").unwrap_or("0");
        let mut body = vec![0; length.parse().unwrap()];
        socket.read_exact(&mut body).await?;
        request.body = String::from_utf8(body).unwrap();

        let mut number = 0;
        self.requests.send_modify(|all| {
            all.push(request.clone());
            number = all.len();
        });
        match (self.script)(number, &request) {
            Act::Send(bytes) => socket.write_all(&bytes).await?,
            Act::SendAfter(count, bytes) => {
                self.got(count).await;
                socket.write_all(&bytes).await?;
            }
            Act::Hold(bytes) => {
                socket.write_all(&bytes).await?;
                socket.flush().await?;
                socket.read_u8().await?;
            }
            Act::Flood => {
                socket.write_all(b"HTTP/1.1 200 \r\n\r\n").await?;
                for _ in 0..1024 {
                    socket.write_all(&[b' '; 65_536]).await?;
                }
                self.drained.store(true, Ordering::SeqCst);
            }
        }
        socket.shutdown().await
    }
}
