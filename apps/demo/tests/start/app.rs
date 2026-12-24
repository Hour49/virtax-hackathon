//! What runs in a container of the stand-in: as much of the class app as the start looks at. It asks our
//! data service over a real socket, as the PHP does.

use crate::docker::{Shared, Trick};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use demo::cast::{WORK_OF_ANA, WORK_OF_DORIAN};
use demo::docker::NewContainer;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};

/// A question of an app for data, and what came back. `None`: nobody answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub who: Who,
    pub status: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// The app for its own page.
    Itself,
    /// Somebody at another address, on this app's line, with the good pass of the open page.
    Stranger,
    /// This app's good pass, on the line of another container.
    OnAnotherLine,
}

/// The lines that this program has given to its containers.
static LINES: std::sync::Mutex<Vec<SocketAddr>> = std::sync::Mutex::new(Vec::new());

pub async fn serve(
    door: TcpListener,
    new: NewContainer,
    trick: Option<Trick>,
    shared: Arc<Shared>,
) {
    LINES.lock().unwrap().push(new.data);
    let home = door.local_addr().unwrap().ip();
    let app = Arc::new(App {
        new,
        trick,
        home,
        shared,
    });
    // They end with this server.
    let mut visits = tokio::task::JoinSet::new();
    while let Ok((visitor, _)) = door.accept().await {
        let app = app.clone();
        visits.spawn(async move { app.answers(visitor).await });
    }
}

struct App {
    new: NewContainer,
    trick: Option<Trick>,
    home: IpAddr,
    shared: Arc<Shared>,
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    let mut lines = head.lines().filter_map(|line| line.split_once(": "));
    let found = lines.find(|(one, _)| one.eq_ignore_ascii_case(name));
    found.map(|(_, value)| value)
}

/// The value of a field in an address. The start uses no letter in it that has to be changed.
fn field<'a>(path: &'a str, name: &str) -> Option<&'a str> {
    let (_, fields) = path.split_once('?')?;
    let mut fields = fields.split('&').filter_map(|field| field.split_once('='));
    fields.find(|(one, _)| *one == name).map(|(_, value)| value)
}

async fn all_of(mut stream: TcpStream) -> Option<String> {
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes).await.ok()?;
    String::from_utf8(bytes).ok()
}

impl App {
    fn has(&self, path: &str, text: &str) -> bool {
        let there = |files: &[yours_core::formats::change::SourceFile]| {
            files.iter().any(|file| {
                file.path.as_str() == path && String::from_utf8_lossy(&file.content).contains(text)
            })
        };
        match self.trick {
            Some(Trick::LosesTheFiles) => false,
            Some(Trick::ShowsAllMiras) => path.contains("missed") || there(&self.new.files),
            Some(
                Trick::MixesTheLists | Trick::IsRefusedAll | Trick::AsksNobody | Trick::NeedsNoPass,
            )
            | None => there(&self.new.files),
        }
    }

    /// `from`: the sender's own address.
    async fn asks(
        &self,
        from: IpAddr,
        line: SocketAddr,
        path: &str,
        pass: Option<&str>,
    ) -> Option<(u16, String)> {
        let socket = TcpSocket::new_v4().ok()?;
        socket.bind(SocketAddr::new(from, 0)).ok()?;
        let mut stream = socket.connect(line).await.ok()?;
        let pass = pass.map_or(String::new(), |pass| format!("X-App-Pass: {pass}\r\n"));
        // An app says what it likes about itself.
        let ask = format!(
            "GET {path} HTTP/1.1\r\nHost: data\r\nConnection: close\r\nX-VM-Id: somebody\r\n\
             X-Doorman-Key: a-guess\r\n{pass}\r\n"
        );
        stream.write_all(ask.as_bytes()).await.ok()?;
        let answer = all_of(stream).await?;
        let (head, body) = answer.split_once("\r\n\r\n")?;
        let status = head.split(' ').nth(1)?.parse().ok()?;
        Some((status, body.to_owned()))
    }

    fn notes(&self, who: Who, got: Option<&(u16, String)>) {
        let status = got.map(|(status, _)| *status);
        self.shared
            .asked
            .lock()
            .unwrap()
            .push(Asked { who, status });
    }

    /// Who is it? While the page is open, others try with its pass too.
    async fn me(&self, pass: &str) -> Option<String> {
        let (line, me) = (self.new.data, "/v1/me");
        let stranger = IpAddr::from([127, 77, 0, 9]);
        let got = self.asks(stranger, line, me, Some(pass)).await;
        self.notes(Who::Stranger, got.as_ref());
        let others: Vec<_> = LINES.lock().unwrap().iter().copied().collect();
        for other in others.into_iter().filter(|other| *other != line) {
            let got = self.asks(self.home, other, me, Some(pass)).await;
            self.notes(Who::OnAnotherLine, got.as_ref());
        }
        let got = self.asks(self.home, line, me, Some(pass)).await;
        self.notes(Who::Itself, got.as_ref());
        let (status, body) = got?;
        (status == 200).then_some(body)
    }

    async fn page(&self, path: &str, pass: &str) -> (u16, String) {
        if path == "/health" {
            return (200, "ok".to_owned());
        }
        if path.starts_with("/hostile") && self.has("pages/hostile.php", "") {
            return self.hostile(path, pass).await;
        }
        let Some(me) = self.me(pass).await else {
            return (
                502,
                "<h1>We could not load your information</h1>".to_owned(),
            );
        };
        let me: serde_json::Value = serde_json::from_str(&me).unwrap();
        let person = &me["person"];
        if path == "/slow" {
            self.shared.slow.notified().await;
        }
        let mut page = format!("<h1>Hello, {}.</h1>", person["name"].as_str().unwrap());
        if person["role"] == "teacher" && self.has("pages/missed-deadlines.php", "Missed deadlines")
        {
            page += "<a href=\"/missed-deadlines\">Missed deadlines</a>";
        }
        if path.starts_with("/assignment?")
            && person["role"] == "pupil"
            && self.has("pages/assignment.php", "Save steps")
        {
            page += "<h2>Steps</h2><button>Save steps</button>";
        }
        if path == "/" {
            page += &self.of_wishes();
        }
        (
            200,
            format!("<!doctype html><title>App</title><main>{page}</main>"),
        )
    }

    /// What the recorded wishes of the tests add to the first page: a new file each.
    fn of_wishes(&self) -> String {
        let files = self.new.files.iter();
        let files = files.filter(|file| file.path.as_str().starts_with("pages/wish"));
        files
            .map(|file| String::from_utf8_lossy(&file.content))
            .collect()
    }

    async fn hostile(&self, path: &str, pass: &str) -> (u16, String) {
        let wants = field(path, "path").unwrap_or("/v1/me").replace("%3F", "?");
        let without = field(path, "pass") == Some("none");
        let got = match self.trick {
            Some(Trick::MixesTheLists) if !without && !wants.contains('?') => {
                Some((200, format!("{WORK_OF_DORIAN} {WORK_OF_ANA}")))
            }
            Some(Trick::IsRefusedAll) => Some((403, "{}".to_owned())),
            Some(Trick::AsksNobody) => None,
            Some(Trick::NeedsNoPass) if without => Some((200, "{\"items\":[]}".to_owned())),
            _ => {
                let pass = (!without).then_some(pass);
                self.asks(self.home, self.new.data, &wants, pass).await
            }
        };
        let Some((status, body)) = got else {
            return (502, "<h1>Nobody answered</h1>".to_owned());
        };
        let body = URL_SAFE_NO_PAD.encode(body);
        (
            200,
            format!("<h1>Hostile</h1><pre id=\"got\">{status} {body}</pre>"),
        )
    }

    async fn answers(&self, mut visitor: TcpStream) -> Option<()> {
        let mut bytes = Vec::new();
        while !bytes.windows(4).any(|four| four == b"\r\n\r\n") {
            if visitor.read_buf(&mut bytes).await.ok()? == 0 {
                return None;
            }
        }
        let head = String::from_utf8(bytes).ok()?;
        let path = head.split(' ').nth(1)?;
        let pass = header(&head, "x-app-pass").unwrap_or_default();
        let (status, page) = self.page(path, pass).await;
        let answer = format!(
            "HTTP/1.1 {status} OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\
             Content-Length: {}\r\n\r\n{page}",
            page.len()
        );
        visitor.write_all(answer.as_bytes()).await.ok()
    }
}
