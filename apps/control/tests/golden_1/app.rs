//! The app in the machines. It shows its files as they are, so whatever a wish changes in them is what a person
//! sees. A page can keep one text for the person, and asks the data endpoint of `control` for it.

use crate::shell::{DOORMAN, Street, status};
use control::frame::FORM_ID;
use control::shell::data::{KEY_HEADER, MACHINE_HEADER};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};
use yours_core::Answer;
use yours_core::formats::change::FilePath;
use yours_core::ids::Hash;
use yours_core::machine::Purpose;
use yours_core::ports::guest::{CommandResult, DialError, Identity, Method, Page};
use yours_core::ports::ledger::Ledger;
use yours_core::serves::{Serves, World};
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::platform::FakePlatform;

/// The start page of the normal app.
pub const HOME: &str = "<h1>Home</h1>\n<p>Your tasks</p>\n";
/// In a file: the ID of the form that this page may send.
pub const FORM: &str = "{form}";
/// In a file: this page throws. Then the class app shows its own page with the status 502.
pub const THROWS: &str = "{throws}";
/// The AI has to put the family of the wish here. `{note f7c2}` is then what the person saved with it.
pub const FAMILY: &str = "the-family";
/// In a file: what is sent from this page is work for assignment 5. That is a save of the app itself, and not a
/// small record of a wish.
pub const HANDS_IN: &str = "{hands in}";
/// In a file: a message to this person, as the data service has it. It stands on the page and in no file, so nobody finds it in
/// a question because of the files in there.
pub const MESSAGE: &str = "{message}";
pub const SECRET: [&str; 2] = ["Ana Mara", "0700 000 000"];
/// The start page of an app whose names we know (`contracts/check/app-names.json`).
pub const TASKS: &str = r#"<link rel="stylesheet" href="/app.css">
<nav><a href="/">Assignments</a> <a href="/messages">Messages</a></nav>
<h1>Assignments</h1>
<p>{message}</p>
<h2><a href="/assignment">Compare two leaves</a></h2>
<p><span>Deadline: 30 Dec 2026, 16:00</span></p>
"#;
/// The other page of that app. Its form is answered with a page and not with a redirect.
const MESSAGES: &str = r#"<h1>Messages</h1><p>{message}</p>
<form method="post" action="/messages"><input type="hidden" name="_form_id" value="{form}">
<label>Work <input name="text"></label><button>Send message</button></form>
"#;
/// It opens once, and then the app can't show it any more.
pub const ONCE: &str = "/once";
/// Its style file.
pub const STYLE: &str = "h1{color:rgb(1,2,3)}";
/// What the class app says about every refusal (`DataFailure` in its `lib/api.php`). Its machine learns no more.
pub const REFUSED: &str =
    "The data service refused this request. Reopen the page and check your access.";
const KEY: &str = "step";

/// Who was shown a page of the live system, and from which files.
#[derive(Debug, Clone, PartialEq)]
pub struct Served {
    pub serves: Serves,
    pub files: BTreeMap<FilePath, Hash>,
    /// Method and path.
    pub asked: String,
}

pub struct App {
    pub data: Street,
    pub platform: Weak<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub served: Arc<Mutex<Vec<Served>>>,
}

impl App {
    async fn page(&self, visit: &Visit<'_>) -> Page {
        let path = visit.request.path.as_str();
        if path == "/health" {
            return html(200, "ok");
        }
        let platform = self.platform.upgrade().unwrap();
        let machine = platform.who_is(visit.address).await.unwrap();
        let row = self.ledger.machine(&machine).await.unwrap().unwrap();
        let files = visit.inside.lock().unwrap().files.clone();
        if let (World::Live, Purpose::App(serves)) = (&row.world, row.purpose) {
            let hashes = files.iter();
            let hashes = hashes.map(|(path, text)| (path.clone(), Hash::of(text)));
            self.served.lock().unwrap().push(Served {
                serves,
                files: hashes.collect(),
                asked: format!("{:?} {path}", visit.request.method),
            });
        }
        if path == "/app.css" {
            return Page {
                status: 200,
                headers: vec![("content-type".into(), "text/css; charset=utf-8".into())],
                body: STYLE.into(),
            };
        }
        let Some(text) = self.shows(path, &files) else {
            return html(404, "no such page");
        };
        if text.contains(THROWS) {
            return html(502, "<h1>Page unavailable</h1>");
        }
        let form = header(visit, "x-app-form-id");
        let text = text.replace(FORM, form);
        if text.contains(HANDS_IN) {
            return self.hands_in(visit, machine.as_str(), &text).await;
        }
        let Some((before, rest)) = text.split_once("{note ") else {
            return html(200, &text);
        };
        let (family, after) = rest.split_once('}').unwrap();
        let path = format!("/v1/extras/{family}/{KEY}");
        if visit.request.method == Method::Post {
            let sent = json!({ "value": sent(&visit.request.body) }).to_string();
            let (headers, line) = (saves(form), format!("PUT {path}"));
            let saved = self.ask(visit, machine.as_str(), &line, &headers, &sent);
            if status(&saved.await) != "200" {
                return html(409, "not saved");
            }
            let mut answer = html(303, "");
            let back = visit.request.path.clone();
            answer.headers.push(("location".into(), back));
            return answer;
        }
        let line = format!("GET {path}");
        let answer = self.ask(visit, machine.as_str(), &line, "", "").await;
        assert_eq!(status(&answer), "200", "{answer}");
        let note: Value = serde_json::from_str(answer.rsplit("\r\n\r\n").next().unwrap()).unwrap();
        let note = note["value"].as_str().unwrap_or("nothing yet");
        html(200, &format!("{before}{note}{after}"))
    }

    /// What stands in the file of this page, or one of the pages that every app of ours has.
    fn shows(&self, path: &str, files: &BTreeMap<FilePath, Vec<u8>>) -> Option<String> {
        let name = if path == "/" { "/home" } else { path };
        let file = FilePath::new(format!("pages{name}.php")).unwrap();
        let text = match files.get(&file) {
            Some(text) => String::from_utf8(text.clone()).unwrap(),
            None if path == "/messages" => MESSAGES.to_owned(),
            None if path == ONCE && self.was_asked_for(ONCE) < 2 => TASKS.to_owned(),
            None if path == ONCE => THROWS.to_owned(),
            None => return None,
        };
        let [name, number] = SECRET;
        Some(text.replace(MESSAGE, &format!("Dear {name}, call me on {number}")))
    }

    fn was_asked_for(&self, path: &str) -> usize {
        let served = self.served.lock().unwrap();
        let same = served.iter().filter(|one| one.asked.ends_with(path));
        same.count()
    }

    /// The page with the form, and what became of it on top.
    async fn hands_in(&self, visit: &Visit<'_>, machine: &str, page: &str) -> Page {
        if visit.request.method != Method::Post {
            return html(200, &page.replace(HANDS_IN, ""));
        }
        let work = json!({ "assignment": 5, "work": sent(&visit.request.body) }).to_string();
        let headers = saves(header(visit, "x-app-form-id"));
        let saved = self.ask(visit, machine, "POST /v1/submissions", &headers, &work);
        match status(&saved.await) {
            "201" => html(200, &page.replace(HANDS_IN, "Handed in.")),
            _ => html(403, &page.replace(HANDS_IN, REFUSED)),
        }
    }

    /// What the doorman makes of the app's request.
    async fn ask(
        &self,
        visit: &Visit<'_>,
        machine: &str,
        line: &str,
        headers: &str,
        body: &str,
    ) -> String {
        let (pass, length) = (header(visit, "x-app-pass"), body.len());
        let ask = format!(
            "{line} HTTP/1.1\r\nHost: data\r\nConnection: close\r\n{KEY_HEADER}: {DOORMAN}\r\n\
             {MACHINE_HEADER}: {machine}\r\nx-app-pass: {pass}\r\n{headers}\
             Content-Length: {length}\r\n\r\n{body}"
        );
        self.data.ask(ask.as_bytes()).await
    }
}

/// The headers of a save, besides the pass.
fn saves(form: &str) -> String {
    format!(
        "x-app-form-id: {form}\r\nx-app-step: 1\r\nContent-Type: application/json; charset=utf-8\r\n"
    )
}

/// The only field besides the ID of the form.
fn sent(body: &[u8]) -> String {
    let fields = String::from_utf8(body.to_vec()).unwrap();
    let mut fields = fields.split('&').filter_map(|field| field.split_once('='));
    let (_, text) = fields.find(|(name, _)| !decoded(name).eq(FORM_ID)).unwrap();
    decoded(text)
}

fn decoded(text: &str) -> String {
    let mut parts = text.split('%');
    let mut bytes = parts.next().unwrap().replace('+', " ").into_bytes();
    for part in parts {
        let (code, rest) = part.split_at(2);
        bytes.push(u8::from_str_radix(code, 16).unwrap());
        bytes.extend(rest.replace('+', " ").bytes());
    }
    String::from_utf8(bytes).unwrap()
}

fn header<'a>(visit: &'a Visit<'_>, name: &str) -> &'a str {
    let mut headers = visit.request.headers.iter();
    let found = headers.find(|(known, _)| known == name);
    found.map(|(_, value)| value.as_str()).unwrap()
}

fn html(status: u16, body: &str) -> Page {
    Page {
        status,
        headers: vec![("content-type".into(), "text/html; charset=utf-8".into())],
        body: format!("<!doctype html><body><main>{body}</main></body>").into(),
    }
}

impl GuestApp for App {
    fn answer<'a>(&'a self, visit: Visit<'a>) -> Answer<'a, Page, DialError> {
        Box::pin(async move { Ok(self.page(&visit).await) })
    }

    fn command(&self, inside: &mut Inside, command: &[String]) -> CommandResult {
        PlainApp.command(inside, command)
    }
}
