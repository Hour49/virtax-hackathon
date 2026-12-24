//! People who save through the router, as a browser does it. What each of them heard is written down,
//! so that the database can be compared with it afterwards.

use control::frame::{FORM_ID, SIGN_IN};
use serde_json::json;
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};
use yours_core::formats::class_app_v1::MOST_SENT;

/// Everybody who may send messages. The first three begin, and the others take over from them.
const PEOPLE: [&str; 8] = [
    "pupil-1",
    "pupil-2",
    "pupil-3",
    "pupil-4",
    "pupil-5",
    "pupil-6",
    "teacher-1",
    "teacher-2",
];
/// So many save at the same time.
const AT_ONCE: usize = 3;
/// The data service refuses who sends too much in a day. So everybody stops well before that, and has a few
/// messages from the invented school already.
const MOST_SAVES: usize = MOST_SENT - 10;
/// Between two saves of one person. The page shows at most 1,000 messages, and a run takes minutes.
const PAUSE: Duration = Duration::from_millis(300);

/// Who saves, and how fast.
pub struct Group {
    /// The first ones begin, and the others take over from them.
    pub people: Vec<String>,
    pub at_once: usize,
    /// The number of the first save. Nobody uses a number twice, also not in two groups.
    pub from: usize,
    /// The number of the last one.
    pub to: usize,
    pub pause: Duration,
}

impl Group {
    pub fn everybody() -> Self {
        Self {
            people: PEOPLE.map(str::to_owned).into(),
            at_once: AT_ONCE,
            from: 1,
            to: MOST_SAVES,
            pause: PAUSE,
        }
    }
}

/// The heading that only the wish to put messages away has.
const PUT_AWAY: &str = "Messages to deal with";
/// A page that only release 2 has. It is in every menu.
pub const NEW: &str = "Upcoming work";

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

pub struct Person {
    pub name: String,
    pub server: SocketAddr,
    pub session: Option<String>,
}

/// An open page with a form, and the cookie of its address.
struct Open {
    host: String,
    cookie: String,
    page: String,
}

pub fn now() -> u128 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap().as_millis()
}

pub fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.split_once(before)?
        .1
        .split_once(after)
        .map(|(found, _)| found)
}

/// A page with messages that came whole is a line in the file `looks` beside this one, for `evidence/history/check.py`:
/// when it was asked for and had, who had it, of which release it is, whether the wish to put messages away is on it,
/// and each text of a save on it.
pub fn write_look(file: &str, asked: u128, had: u128, who: &str, page: &str) {
    if !page.starts_with("HTTP/1.1 200") || !page.contains("</html>") {
        return;
    }
    // The whole text of a message, so that save-pupil-1-10 is not taken for save-pupil-1-1.
    let texts = page.split(">save-").skip(1);
    let texts = texts.filter_map(|one| one.split_once('<'));
    let saves: Vec<_> = texts.map(|(text, _)| format!("save-{text}")).collect();
    let release = if page.contains(NEW) { "new" } else { "old" };
    let look = json!({ "asked": asked, "had": had, "who": who, "release": release,
        "wish": page.contains(PUT_AWAY), "saves": saves });
    append_look(file, &look);
}

/// One more line for `looks`.
pub fn append_look(file: &str, line: &serde_json::Value) {
    let file = Path::new(file).with_file_name("looks");
    let log = OpenOptions::new().create(true).append(true).open(file);
    // In one call, or the lines of two people get mixed.
    log.unwrap()
        .write_all(format!("{line}\n").as_bytes())
        .unwrap();
}

/// The first choice of a list that is not "choose one".
fn first_choice<'a>(page: &'a str, name: &str) -> Option<&'a str> {
    let list = between(page, &format!("name=\"{name}\""), "</select>")?;
    let values = list.split("<option value=\"").skip(1);
    let mut values = values.filter_map(|one| one.split_once('"').map(|(value, _)| value));
    values.find(|value| !value.is_empty())
}

/// `None`: no answer, or not all of it.
pub async fn ask(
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
    pub fn app(&self) -> String {
        format!("app.localhost:{}", self.server.port())
    }

    pub async fn sign_in(&self) -> Option<String> {
        let page = ask(self.server, "GET /", &self.app(), "", "").await?;
        let browser = between(&page, "set-cookie: ", ";")?;
        let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"")?;
        let form = format!("{FORM_ID}={form}&person={}", self.name);
        let line = format!("POST {SIGN_IN}");
        let answer = ask(self.server, &line, &self.app(), browser, &form).await?;
        between(&answer, "set-cookie: ", ";").map(str::to_owned)
    }

    /// Signs in once. The session is in the live database, so it lasts longer than `control`.
    async fn opens(&mut self, file: Option<&str>) -> Option<Open> {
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
        open.loads(self.server, file, &self.name)
            .await
            .then_some(open)
    }
}

impl Open {
    async fn loads(&mut self, server: SocketAddr, file: Option<&str>, who: &str) -> bool {
        let asked = now();
        let page = ask(server, "GET /messages", &self.host, &self.cookie, "").await;
        self.page = page.unwrap_or_default();
        if let Some(file) = file {
            write_look(file, asked, now(), who, &self.page);
        }
        self.page.starts_with("HTTP/1.1 200")
    }

    async fn saves(&self, server: SocketAddr, text: &str) -> Heard {
        // A wish can put forms of its own on this page, so this is about the one with a recipient.
        let mut forms = self.page.split("<form").skip(1);
        let form = forms.find(|form| form.contains("name=\"to\"")).unwrap();
        let field = |name: &str| between(form, &format!("name=\"{name}\" value=\""), "\"");
        let form = format!(
            "{FORM_ID}={}&to={}&about_pupil={}&text={text}",
            field(FORM_ID).unwrap(),
            first_choice(form, "to").unwrap(),
            first_choice(form, "about_pupil").unwrap(),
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
        name: PEOPLE[0].to_owned(),
        server,
        session: None,
    };
    loop {
        if let Some(open) = person.opens(None).await {
            return open.page;
        }
        sleep(Duration::from_millis(100)).await;
    }
}

pub async fn save(server: SocketAddr, file: &str, group: Group) {
    let people = Arc::new(Mutex::new(VecDeque::from(group.people.clone())));
    let group = Arc::new(group);
    let mut all = tokio::task::JoinSet::new();
    for _ in 0..group.at_once {
        let (people, group) = (people.clone(), group.clone());
        all.spawn(one_after_the_other(server, people, file.to_owned(), group));
    }
    while let Some(ended) = all.join_next().await {
        ended.unwrap();
    }
}

async fn one_after_the_other(
    server: SocketAddr,
    people: Arc<Mutex<VecDeque<String>>>,
    file: String,
    group: Arc<Group>,
) {
    while !is_over(&file) {
        let next = people.lock().unwrap().pop_front();
        let Some(name) = next else {
            panic!("the run took so long that nobody may send any more")
        };
        one(server, name, &file, &group).await;
    }
}

pub fn is_over(file: &str) -> bool {
    Path::new(&format!("{file}.stop")).exists()
}

/// Lines: when it was sent, when the answer came, the text, and what the person heard.
async fn one(server: SocketAddr, name: String, file: &str, group: &Group) {
    let log = OpenOptions::new().create(true).append(true).open(file);
    let mut log = log.unwrap();
    let mut person = Person {
        name: name.clone(),
        server,
        session: None,
    };
    let mut open = None;
    let mut number = group.from - 1;
    while number < group.to && !is_over(file) {
        let Some(page) = &mut open else {
            open = person.opens(Some(file)).await;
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
        if !matches!(heard, Heard::Saved) || !page.loads(server, Some(file), &name).await {
            open = None;
        }
        // Whoever is told to stop does so at once, however long the pause is.
        let pause = tokio::time::Instant::now() + group.pause;
        while tokio::time::Instant::now() < pause && !is_over(file) {
            sleep(Duration::from_millis(100).min(group.pause)).await;
        }
    }
}
