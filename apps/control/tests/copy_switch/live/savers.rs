//! People who save through the router, as a browser does it. What each of them heard is written down,
//! so that the database can be compared with it afterwards.

use control::frame::{FORM_ID, Pages, SIGN_IN};
use control::router::{GivenBack, OurPage, OurPages, Typed};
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
use yours_core::choice::{Notice, WhyNot};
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
/// Whoever is told to stop still looks at the page after their last save, and tries it for so long.
const LAST_LOOK: Duration = Duration::from_secs(60);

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
    /// So long after the stop, the page after the last save has to be there.
    pub last_look: Duration,
}

impl Group {
    pub fn everybody() -> Self {
        Self {
            people: PEOPLE.map(str::to_owned).into(),
            at_once: AT_ONCE,
            from: 1,
            to: MOST_SAVES,
            pause: PAUSE,
            last_look: LAST_LOOK,
        }
    }
}

/// The heading that only the wish to put messages away has.
const PUT_AWAY: &str = "Messages to deal with";
/// A page that only release 2 has. It is in every menu.
pub const NEW: &str = "Upcoming work";

const NO_ANSWER: &str = "broken no-answer";

/// What the person knows about a save.
enum Heard {
    /// It is saved: the app sent them on to the next page.
    Saved,
    /// We said that nothing was saved, on this page.
    Nothing(String),
    /// It was refused, by the app or by us, with this page. Nothing was saved then either, but they are not told so.
    Refused(String),
    /// No answer, or one that leaves it open. What came, as `opens` says it.
    Unknown(String),
}

pub struct Person {
    pub name: String,
    pub server: SocketAddr,
    pub session: Option<String>,
}

/// An open page with a form, and the cookie of its address.
struct Open {
    app: App,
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
    append(file, "looks", &look.to_string());
}

/// What somebody who saves got instead of a page is a line in the file `got`, in the form of `seen` (`seen.rs`): when
/// they asked, when they had it, who, and what it was.
fn write_got(file: &str, asked: u128, who: &str, word: &str) {
    append(file, "got", &format!("{asked} {} {who} {word}", now()));
}

/// One more line in the file with this name beside `file`.
pub fn append(file: &str, name: &str, line: &str) {
    let file = Path::new(file).with_file_name(name);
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

    /// `Err`: which of the two answers was not the right one, and its title.
    pub async fn sign_in(&self) -> Result<String, String> {
        let page = ask(self.server, "GET /", &self.app(), "", "").await;
        let page = page.ok_or("no-sign-in no-answer")?;
        let wrong = |page: &str| format!("no-sign-in {} {}", status(page), title(page));
        let browser = between(&page, "set-cookie: ", ";").ok_or_else(|| wrong(&page))?;
        let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"");
        let form = form.ok_or_else(|| wrong(&page))?;
        let form = format!("{FORM_ID}={form}&person={}", self.name);
        let line = format!("POST {SIGN_IN}");
        let answer = ask(self.server, &line, &self.app(), browser, &form).await;
        let answer = answer.ok_or("no-sign-in no-answer")?;
        let session = between(&answer, "set-cookie: ", ";");
        session.map(str::to_owned).ok_or_else(|| wrong(&answer))
    }

    /// The page with their messages. `None`: it did not come whole, and what came is written down.
    async fn opens_messages(&mut self, file: Option<&str>) -> Option<Open> {
        let asked = now();
        match opens(self).await {
            Ok((app, _)) => {
                let page = String::new();
                let mut open = Open { app, page };
                open.loads(self.server, file, &self.name)
                    .await
                    .then_some(open)
            }
            Err(word) => {
                if let Some(file) = file {
                    write_got(file, asked, &self.name, &word);
                }
                None
            }
        }
    }
}

pub fn status(page: &str) -> &str {
    page.split(' ').nth(1).unwrap_or("none")
}

/// An open app: its address and its cookie.
pub struct App {
    pub host: String,
    pub cookie: String,
}

/// Signs in once: the session is in the live database, so it lasts longer than `control`. Gives the app, and our page
/// around it. `Err`: what came instead, in one word and its status.
pub async fn opens(person: &mut Person) -> Result<(App, String), String> {
    if person.session.is_none() {
        person.session = Some(person.sign_in().await?);
    }
    let session = person.session.as_deref().unwrap();
    let frame = ask(person.server, "GET /", &person.app(), session, "").await;
    let frame = frame.ok_or(NO_ANSWER)?;
    let source = between(&frame, "src=\"http://", "\"");
    let source =
        source.ok_or_else(|| format!("broken no-frame-{} {}", status(&frame), title(&frame)))?;
    let (host, path) = source.split_once('/').unwrap();
    let entered = ask(person.server, &format!("GET /{path}"), host, "", "").await;
    let entered = entered.ok_or(NO_ANSWER)?;
    let cookie = between(&entered, "set-cookie: ", ";").ok_or_else(|| instead(&entered))?;
    let app = App {
        host: host.to_owned(),
        cookie: cookie.to_owned(),
    };
    Ok((app, frame))
}

/// The titles of our own pages that ask to try again, from `control` itself, and what they ask for.
fn ours() -> Vec<(String, &'static str)> {
    let typed = None;
    // The reason is in the text and not in the title.
    let why = WhyNot::NotSure;
    let mut pages = vec![
        (
            OurPage::Starting {
                typed: typed.clone(),
            },
            "asked-to-wait",
        ),
        (OurPage::Updating { typed }, "asked-to-wait"),
        (OurPage::Moved, "asked-to-open-again"),
        // Ours, but no good page: a run passes only without one.
        (OurPage::SlowData { loads_again: true }, "told-it-is-slow"),
    ];
    for why in [GivenBack::AppUpdated, GivenBack::FormOver] {
        // Nothing was saved, they are told so, and their text is still there.
        let typed = Typed(vec![]);
        pages.push((OurPage::GivenBack { why, typed }, "given-back"));
    }
    for notice in [
        Notice::AppUpdated,
        Notice::VersionCameAlong,
        Notice::OldVersionStays(why),
        Notice::VersionLeftBehind(why),
    ] {
        // Not a good page, and not a broken one: whoever had the app open hears it once (spec 03).
        pages.push((OurPage::AfterUpdate { notice }, "told-of-the-update"));
    }
    let title = |page: &OurPage| title(&String::from_utf8(Pages.html(page)).unwrap()).to_owned();
    pages
        .iter()
        .map(|(page, word)| (title(page), *word))
        .collect()
}

fn title(page: &str) -> &str {
    between(page, "<title>", "</title>").unwrap_or("no title")
}

/// A page without the app in it. Some of ours ask to try again, and are no broken page. Of a broken one, its title is
/// written down too.
fn instead(page: &str) -> String {
    let title = title(page);
    match ours().iter().find(|(ours, _)| ours == title) {
        Some((_, word)) => format!("{word} {}", status(page)),
        None => format!("broken {} {title}", status(page)),
    }
}

/// `Err`: it is no page of the app, or not all of it.
pub fn is_whole(page: &str) -> Result<(), String> {
    if status(page) != "200" {
        return Err(instead(page));
    }
    // A PHP error in the middle ends it early.
    if !page.contains("</html>") || !page.contains("<nav") {
        return Err("broken cut-off".to_owned());
    }
    Ok(())
}

impl Open {
    async fn loads(&mut self, server: SocketAddr, file: Option<&str>, who: &str) -> bool {
        let asked = now();
        let App { host, cookie } = &self.app;
        let page = ask(server, "GET /messages", host, cookie, "").await;
        let is_whole = page.as_deref().map_or(Err(NO_ANSWER.to_owned()), is_whole);
        self.page = page.unwrap_or_default();
        if let Some(file) = file {
            write_look(file, asked, now(), who, &self.page);
            if let Err(word) = &is_whole {
                write_got(file, asked, who, word);
            }
        }
        is_whole.is_ok()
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
        let App { host, cookie } = &self.app;
        let answer = ask(server, "POST /messages", host, cookie, &form).await;
        match answer {
            Some(answer) if answer.starts_with("HTTP/1.1 303") => Heard::Saved,
            Some(answer) if answer.contains("Nothing was saved") => {
                Heard::Nothing(instead(&answer))
            }
            Some(answer) if answer.starts_with("HTTP/1.1 403") => {
                Heard::Refused(format!("refused 403 {}", title(&answer)))
            }
            Some(answer) => Heard::Unknown(instead(&answer)),
            None => Heard::Unknown(NO_ANSWER.to_owned()),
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
        if let Some(open) = person.opens_messages(None).await {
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

/// Everybody saves quickly while the file `FILE.quick` is there, so that somebody saves in a short stop too.
fn pause_now(file: &str, group: &Group) -> Duration {
    if Path::new(&format!("{file}.quick")).exists() {
        group.pause.min(PAUSE)
    } else {
        group.pause
    }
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
            open = person.opens_messages(Some(file)).await;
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
        let (word, got) = match &heard {
            Heard::Saved => ("saved", None),
            Heard::Nothing(got) => ("nothing", Some(got)),
            Heard::Refused(got) => ("refused", Some(got)),
            Heard::Unknown(got) => ("unknown", Some(got)),
        };
        // In one call, or the lines of two people get mixed.
        let line = format!("{sent} {} {text} {word}\n", now());
        log.write_all(line.as_bytes()).unwrap();
        if let Some(got) = got {
            write_got(file, sent, &name, got);
        }
        if matches!(heard, Heard::Saved) {
            // Later than the time in `file`, also by a clock that counts ms.
            sleep(Duration::from_millis(2)).await;
            if !page.loads(server, Some(file), &name).await {
                open = Some(opens_until_whole(&mut person, file, group.last_look).await);
            }
        } else {
            open = None;
        }
        // Whoever is told to stop does so at once, however long the pause is.
        let since = tokio::time::Instant::now();
        while since.elapsed() < pause_now(file, group) && !is_over(file) {
            sleep(Duration::from_millis(100).min(group.pause)).await;
        }
    }
}

/// Every save that was answered with "saved" has a later look by its sender, or the run proves nothing (spec 09). So
/// they go on also after the stop, but not for ever.
async fn opens_until_whole(person: &mut Person, file: &str, last_look: Duration) -> Open {
    let mut stopped = None;
    loop {
        if let Some(open) = person.opens_messages(Some(file)).await {
            return open;
        }
        if is_over(file) {
            let since = stopped.get_or_insert_with(tokio::time::Instant::now);
            assert!(
                since.elapsed() < last_look,
                "{} got no whole page after their last save",
                person.name
            );
        }
        sleep(Duration::from_millis(100)).await;
    }
}
