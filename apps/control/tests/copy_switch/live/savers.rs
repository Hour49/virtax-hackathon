//! People who save through the router, as a browser does it. What each of them heard is written down,
//! so that the database can be compared with it afterwards.

use control::frame::{FORM_ID, SIGN_IN};
use std::fs::OpenOptions;
use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

const PEOPLE: [&str; 3] = ["pupil-1", "pupil-2", "pupil-3"];
/// Between two saves of one person. The page shows at most 1,000 messages, and a run takes minutes.
const PAUSE: Duration = Duration::from_millis(300);

/// What the person knows about a save.
enum Heard {
    /// It is saved: the app sent them on to the next page.
    Saved,
    /// We said that nothing was saved.
    Nothing,
    /// The app said that it was refused. Nothing was saved then either, but they are not told so.
    Refused,
    /// No answer, or one that leaves it open.
    Unknown,
}

struct Person {
    name: &'static str,
    server: SocketAddr,
    session: Option<String>,
}

/// An open page with a form, and the cookie of its address.
struct Open {
    host: String,
    cookie: String,
    page: String,
}

fn now() -> u128 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap().as_millis()
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.split_once(before)?
        .1
        .split_once(after)
        .map(|(found, _)| found)
}

/// The first choice of a list that is not "choose one".
fn first_choice<'a>(page: &'a str, name: &str) -> Option<&'a str> {
    let list = between(page, &format!("name=\"{name}\""), "</select>")?;
    let values = list.split("<option value=\"").skip(1);
    let mut values = values.filter_map(|one| one.split_once('"').map(|(value, _)| value));
    values.find(|value| !value.is_empty())
}

/// `None`: no answer, or not all of it.
async fn ask(
    server: SocketAddr,
    line: &str,
    host: &str,
    cookie: &str,
    form: &str,
) -> Option<String> {
    let request = format!(
        "{line} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nCookie: {cookie}\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{form}",
        form.len()
    );
    let answer = async {
        let mut stream = TcpStream::connect(server).await.ok()?;
        stream.write_all(request.as_bytes()).await.ok()?;
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.ok()?;
        String::from_utf8(answer).ok()
    };
    let answer = timeout(Duration::from_secs(45), answer).await.ok()??;
    answer.starts_with("HTTP/1.1 ").then_some(answer)
}

impl Person {
    fn app(&self) -> String {
        format!("app.localhost:{}", self.server.port())
    }

    async fn sign_in(&self) -> Option<String> {
        let page = ask(self.server, "GET /", &self.app(), "", "").await?;
        let browser = between(&page, "set-cookie: ", ";")?;
        let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"")?;
        let form = format!("{FORM_ID}={form}&person={}", self.name);
        let line = format!("POST {SIGN_IN}");
        let answer = ask(self.server, &line, &self.app(), browser, &form).await?;
        between(&answer, "set-cookie: ", ";").map(str::to_owned)
    }

    /// Signs in once. The session is in the live database, so it lasts longer than `control`.
    async fn opens(&mut self) -> Option<Open> {
        if self.session.is_none() {
            self.session = Some(self.sign_in().await?);
        }
        let session = self.session.as_deref()?;
        let page = ask(self.server, "GET /", &self.app(), session, "").await?;
        let frame = between(&page, "src=\"http://", "\"")?;
        let (host, path) = frame.split_once('/')?;
        let entered = ask(self.server, &format!("GET /{path}"), host, "", "").await?;
        let cookie = between(&entered, "set-cookie: ", ";")?.to_owned();
        let mut open = Open {
            host: host.to_owned(),
            cookie,
            page: String::new(),
        };
        open.loads(self.server).await.then_some(open)
    }
}

impl Open {
    async fn loads(&mut self, server: SocketAddr) -> bool {
        let page = ask(server, "GET /messages", &self.host, &self.cookie, "").await;
        self.page = page.unwrap_or_default();
        self.page.starts_with("HTTP/1.1 200")
    }

    async fn saves(&self, server: SocketAddr, text: &str) -> Heard {
        let field = |name: &str| between(&self.page, &format!("name=\"{name}\" value=\""), "\"");
        let form = format!(
            "{FORM_ID}={}&to={}&about_pupil={}&text={text}",
            field(FORM_ID).unwrap(),
            first_choice(&self.page, "to").unwrap(),
            first_choice(&self.page, "about_pupil").unwrap(),
        );
        let answer = ask(server, "POST /messages", &self.host, &self.cookie, &form).await;
        match answer {
            Some(answer) if answer.starts_with("HTTP/1.1 303") => Heard::Saved,
            Some(answer) if answer.contains("Nothing was saved") => Heard::Nothing,
            Some(answer) if answer.starts_with("HTTP/1.1 403") => Heard::Refused,
            Some(_) | None => Heard::Unknown,
        }
    }
}

/// The page that one person has open now.
pub async fn look(server: SocketAddr) -> String {
    let mut person = Person {
        name: PEOPLE[0],
        server,
        session: None,
    };
    loop {
        if let Some(open) = person.opens().await {
            return open.page;
        }
        sleep(Duration::from_millis(100)).await;
    }
}

pub async fn save(server: SocketAddr, file: &str) {
    let mut all = tokio::task::JoinSet::new();
    for name in PEOPLE {
        all.spawn(one(server, name, file.to_owned()));
    }
    while let Some(ended) = all.join_next().await {
        ended.unwrap();
    }
}

/// Lines: when it was sent, when the answer came, the text, and what the person heard.
async fn one(server: SocketAddr, name: &'static str, file: String) {
    let log = OpenOptions::new().create(true).append(true).open(&file);
    let mut log = log.unwrap();
    let stop = format!("{file}.stop");
    let mut person = Person {
        name,
        server,
        session: None,
    };
    let mut open = None;
    let mut number = 0;
    while !Path::new(&stop).exists() {
        let Some(page) = &mut open else {
            open = person.opens().await;
            if open.is_none() {
                sleep(Duration::from_millis(100)).await;
            }
            continue;
        };
        number += 1;
        // A number is never used twice, so whatever is there twice was saved twice.
        let text = format!("save-{name}-{number}");
        let sent = now();
        let heard = page.saves(server, &text).await;
        let word = match heard {
            Heard::Saved => "saved",
            Heard::Nothing => "nothing",
            Heard::Refused => "refused",
            Heard::Unknown => "unknown",
        };
        // In one call, or the lines of two people get mixed.
        let line = format!("{sent} {} {text} {word}\n", now());
        log.write_all(line.as_bytes()).unwrap();
        if !matches!(heard, Heard::Saved) || !page.loads(server).await {
            open = None;
        }
        sleep(PAUSE).await;
    }
}
