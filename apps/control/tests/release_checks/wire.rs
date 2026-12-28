//! The way to the real class app and back: its pages, and its questions for data.

use control::shell::data::{DataEndpoint, KEY_HEADER, MACHINE_HEADER};
use control::shell::site::Site;
use http::Request;
use std::net::SocketAddr;
use std::sync::{Arc, LazyLock, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, ToSocketAddrs};
use yours_core::Answer;
use yours_core::ids::MachineId;
use yours_core::ports::guest::{CommandResult, DialError, Method, Page};
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};

pub const DOORMAN: &str = "synthetic-doorman-key-for-tests-0001";
/// Where the apps ask for data, in the network of `releases/test`. A test program outside of that network names an
/// address of its own, so that it opens no port to anybody else.
fn data_address() -> String {
    std::env::var("CLASS_APP_DATA").unwrap_or_else(|_| "0.0.0.0:9000".to_owned())
}

/// The line on which the apps ask for data. There is one for the whole program, because they know only one
/// address. One page at a time, so we know whose app asks. In the product the doorman finds that out.
#[derive(Default)]
pub struct Line {
    one: tokio::sync::Mutex<()>,
    whose: Mutex<Option<MachineId>>,
    answers: Mutex<Option<Answers>>,
}

/// Who answers the questions for data.
#[derive(Clone)]
enum Answers {
    Endpoint(Arc<DataEndpoint>),
    /// A program that listens there, as `control` does for the doorman. Only the rehearsals of golden path 1 have one.
    #[allow(dead_code)]
    At(SocketAddr),
}

impl Line {
    /// From now on, this one answers.
    pub fn answers_with(&self, endpoint: DataEndpoint) {
        *self.answers.lock().unwrap() = Some(Answers::Endpoint(Arc::new(endpoint)));
    }

    /// From now on, the questions go to this address, as the doorman brings them.
    #[allow(dead_code)]
    pub fn asks_at(&self, data: SocketAddr) {
        *self.answers.lock().unwrap() = Some(Answers::At(data));
    }

    /// A page of the app at this address, for a visit to one of its machines.
    pub async fn asks(&self, app: impl ToSocketAddrs, visit: &Visit<'_>) -> Page {
        let _one = self.one.lock().await;
        *self.whose.lock().unwrap() = Some(visit.machine.clone());
        let (request, body) = (visit.request, &visit.request.body);
        let method = match request.method {
            Method::Get => "GET",
            Method::Post => "POST",
        };
        // The old version of HTTP ends an answer with the connection.
        let mut head = format!("{method} {} HTTP/1.0\r\nHost: localhost\r\n", request.path);
        for (name, value) in &request.headers {
            if !["host", "content-length", "connection"].contains(&name.as_str()) {
                head += &format!("{name}: {value}\r\n");
            }
        }
        head += &format!("Content-Length: {}\r\n\r\n", body.len());
        let mut app = TcpStream::connect(app).await.unwrap();
        app.write_all(&[head.as_bytes(), body].concat())
            .await
            .unwrap();
        let mut answer = Vec::new();
        app.read_to_end(&mut answer).await.unwrap();
        let (first, headers, body) = split(&answer).unwrap();
        let status = first.split(' ').nth(1).unwrap().parse().unwrap();
        Page {
            status,
            headers,
            body,
        }
    }
}

static LINE: LazyLock<Arc<Line>> = LazyLock::new(|| {
    let line = Arc::new(Line::default());
    let its = line.clone();
    // Each test has a runtime of its own, and this has to outlive it.
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread();
        let runtime = { runtime }.enable_all().build().unwrap();
        runtime.block_on(async {
            its.serve(TcpListener::bind(data_address()).await.unwrap())
                .await;
        });
    });
    line
});

impl Line {
    /// The one of the whole program. The tests run one after the other.
    pub fn to(endpoint: DataEndpoint) -> Arc<Self> {
        LINE.answers_with(endpoint);
        LINE.clone()
    }

    pub async fn serve(self: Arc<Self>, door: TcpListener) {
        while let Ok((app, _)) = door.accept().await {
            tokio::spawn(answer(app, self.clone()));
        }
    }
}

/// The class app of one release. It keeps nothing, so one container is every machine of the release.
pub struct Php {
    pub host: &'static str,
    pub line: Arc<Line>,
}

impl GuestApp for Php {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move { Ok(self.line.asks((self.host, 80), &visit).await) })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}

type Parts = (String, Vec<(String, String)>, Vec<u8>);

/// The first line, the headers and what has come of the body. `None`: the head is not all there.
fn split(bytes: &[u8]) -> Option<Parts> {
    let end = bytes.windows(4).position(|four| four == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&bytes[..end]).unwrap();
    let (first, rest) = head.split_once("\r\n").unwrap_or((head, ""));
    let headers = rest.lines().filter_map(|line| line.split_once(": "));
    let headers = headers.map(|(name, value)| (name.to_lowercase(), value.to_owned()));
    Some((
        first.to_owned(),
        headers.collect(),
        bytes[end + 4..].to_vec(),
    ))
}

/// The whole answer of the program at this address.
async fn brings(data: SocketAddr, request: &Request<Vec<u8>>) -> Vec<u8> {
    let mut head = format!("{} {} HTTP/1.1\r\n", request.method(), request.uri());
    for (name, value) in request.headers() {
        if name != "connection" {
            head += &format!("{name}: {}\r\n", value.to_str().unwrap());
        }
    }
    head += "connection: close\r\n\r\n";
    let mut control = TcpStream::connect(data).await.unwrap();
    let whole = [head.as_bytes(), request.body()].concat();
    control.write_all(&whole).await.unwrap();
    let mut answer = Vec::new();
    control.read_to_end(&mut answer).await.unwrap();
    answer
}

async fn answer(mut app: TcpStream, line: Arc<Line>) {
    let mut bytes = Vec::new();
    let (first, headers, body) = loop {
        if app.read_buf(&mut bytes).await.unwrap() == 0 {
            return;
        }
        let Some(parts) = split(&bytes) else { continue };
        let length = parts.1.iter().find(|(name, _)| name == "content-length");
        let length = length.map_or(0, |(_, value)| value.parse().unwrap());
        if parts.2.len() >= length {
            break parts;
        }
    };
    let mut first = first.split(' ');
    let (method, path) = (first.next().unwrap(), first.next().unwrap());
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in &headers {
        request = request.header(name, value);
    }
    let machine = line.whose.lock().unwrap().clone().unwrap();
    let request = request
        .header(KEY_HEADER, DOORMAN)
        .header(MACHINE_HEADER, machine.as_str());
    let request = request.body(body).unwrap();
    let answers = line.answers.lock().unwrap().clone().unwrap();
    let endpoint = match answers {
        Answers::Endpoint(endpoint) => endpoint,
        Answers::At(data) => {
            let _ = app.write_all(&brings(data, &request).await).await;
            return;
        }
    };
    let answer = endpoint.answer(request).await;
    let mut head = format!("HTTP/1.1 {}\r\nConnection: close\r\n", answer.status());
    for (name, value) in answer.headers() {
        if !["connection", "content-length"].contains(&name.as_str()) {
            head += &format!("{name}: {}\r\n", value.to_str().unwrap());
        }
    }
    head += &format!("Content-Length: {}\r\n\r\n", answer.body().len());
    let whole = [head.as_bytes(), answer.body()].concat();
    // An app that has gone away does no harm.
    let _ = app.write_all(&whole).await;
}
