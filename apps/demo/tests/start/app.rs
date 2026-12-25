//! What runs in a container of the stand-in: as much of the class app as the start looks at. It asks our
//! data service on its line, as the PHP does.

use crate::docker::{Event, Shared, Trick, Way};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use control::frame::escape;
use demo::cast::{WORK_OF_ANA, WORK_OF_DORIAN};
use demo::docker::NewContainer;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex};
use tokio::sync::mpsc::UnboundedReceiver;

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
    /// This app's good pass, on the line of another container.
    OnAnotherLine,
    /// The same, and the question names the machine to which that pass belongs.
    NamesTheMachine,
}

/// The only machine that may use this pass. A pass is signed and not secret, so whoever has one can read that.
fn machine_of(pass: &str) -> String {
    let claims = pass.split('.').nth(1).expect("a pass has three parts");
    let claims = URL_SAFE_NO_PAD.decode(claims).unwrap();
    let claims: serde_json::Value = serde_json::from_slice(&claims).unwrap();
    let machine = claims["machine"].as_str();
    machine.expect("a pass names its machine").to_owned()
}

pub async fn serve(
    mut visitors: UnboundedReceiver<DuplexStream>,
    line: Way,
    new: NewContainer,
    trick: Option<Trick>,
    shared: Arc<Shared>,
) {
    let app = Arc::new(App {
        new,
        trick,
        line,
        shared,
    });
    // They end with this server.
    let mut visits = tokio::task::JoinSet::new();
    while let Some(visitor) = visitors.recv().await {
        let app = app.clone();
        visits.spawn(async move { app.answers(visitor).await });
    }
}

struct App {
    new: NewContainer,
    trick: Option<Trick>,
    /// Its own, on which it asks for data.
    line: Way,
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

async fn all_of(mut stream: DuplexStream) -> Option<String> {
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

    async fn asks(&self, line: &Way, path: &str, pass: Option<&str>) -> Option<(u16, String)> {
        self.asks_as("somebody", line, path, pass).await
    }

    /// An app says what it likes about itself.
    async fn asks_as(
        &self,
        machine: &str,
        line: &Way,
        path: &str,
        pass: Option<&str>,
    ) -> Option<(u16, String)> {
        let (mut stream, its) = duplex(1 << 16);
        line.send(its).ok()?;
        let pass = pass.map_or(String::new(), |pass| format!("X-App-Pass: {pass}\r\n"));
        let ask = format!(
            "GET {path} HTTP/1.1\r\nHost: data\r\nConnection: close\r\nX-VM-Id: {machine}\r\n\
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

    /// Those of the other containers.
    fn other_lines(&self) -> Vec<Way> {
        let mut lines = self.shared.lines.lock().unwrap().clone();
        lines.retain(|line| !line.same_channel(&self.line));
        lines
    }

    /// Who is it? While the page is open, the others try with its pass too.
    async fn me(&self, pass: &str) -> Option<String> {
        let me = "/v1/me";
        for other in self.other_lines() {
            let got = self.asks(&other, me, Some(pass)).await;
            self.notes(Who::OnAnotherLine, got.as_ref());
        }
        let got = self.asks(&self.line, me, Some(pass)).await;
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
            // The page has been open all this time, so its line may still ask.
            let got = self.asks(&self.line, "/v1/me", Some(pass)).await;
            self.notes(Who::Itself, got.as_ref());
        }
        if path == "/named" {
            let machine = machine_of(pass);
            for other in self.other_lines() {
                let got = self.asks_as(&machine, &other, "/v1/me", Some(pass)).await;
                self.notes(Who::NamesTheMachine, got.as_ref());
            }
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
        if path == "/messages" {
            page += &self.messages(pass).await;
        }
        (
            200,
            format!("<!doctype html><title>App</title><main>{page}</main>"),
        )
    }

    /// Each one under its ID, as on the real page. So a real check of the owner can look for one, and finds what the
    /// school of this world has.
    async fn messages(&self, pass: &str) -> String {
        let got = self.asks(&self.line, "/v1/messages", Some(pass)).await;
        let (status, body) = got.expect("our data service answers");
        assert_eq!(status, 200, "{body}");
        let list: serde_json::Value = serde_json::from_str(&body).unwrap();
        let messages = list["items"].as_array().unwrap().iter();
        let messages = messages.map(|one| {
            let text = escape(one["text"].as_str().unwrap());
            format!("<p id=\"message-{}\">{text}</p>", one["id"])
        });
        messages.collect()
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
                self.asks(&self.line, &wants, pass).await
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

    async fn answers(&self, mut visitor: DuplexStream) -> Option<()> {
        let mut bytes = Vec::new();
        while !bytes.windows(4).any(|four| four == b"\r\n\r\n") {
            if visitor.read_buf(&mut bytes).await.ok()? == 0 {
                return None;
            }
        }
        let name = self.new.name.clone();
        self.shared.visited.lock().unwrap().insert(name.clone());
        let head = String::from_utf8(bytes).ok()?;
        let path = head.split(' ').nth(1)?;
        self.shared.happens(Event::Asked {
            name,
            path: path.to_owned(),
        });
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
