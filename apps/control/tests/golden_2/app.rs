//! The app in the machines, in its old and its new release. It shows the wish of its version and what
//! the person saved with it. Each release can read only its own format of the data.

use crate::shell::{DOORMAN, Street, status};
use control::shell::data::{KEY_HEADER, MACHINE_HEADER};
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Weak};
use yours_core::Answer;
use yours_core::ports::guest::{CommandResult, DialError, Identity, Method, Page};
use yours_core::ports::ledger::Ledger;
use yours_testkit::guest::{GuestApp, Inside, PlainApp, Visit};
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::platform::FakePlatform;

/// What a person sees instead of a page of the app that is broken. The router never shows that one.
pub const BROKEN: &str = "Your version of the app has a problem here";

pub struct App {
    pub is_new: bool,
    /// What the plain app says. A check looks for it.
    pub says: &'static str,
    pub data: Street,
    /// For so many requests, the doorman gives up before `control` has them.
    pub gives_up: Arc<AtomicU8>,
    pub platform: Weak<FakePlatform>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
}

/// The file of a wish: its family, and what it shows. Without a line end, no merge would take it.
pub fn wish_file(family: &str, shows: &str) -> String {
    format!("{family}|{shows}\n")
}

impl App {
    async fn page(&self, visit: &Visit<'_>) -> Page {
        if visit.request.path == "/health" {
            return html(200, "ok");
        }
        let platform = self.platform.upgrade().unwrap();
        let machine = platform.who_is(visit.address).await.unwrap();
        let row = self.ledger.machine(&machine).await.unwrap().unwrap();
        // The fixture has no columns, so the app asks which changes the database got.
        let changes = self.live.migrations(&row.world).unwrap();
        if changes.is_empty() == self.is_new {
            return html(500, "broken");
        }
        let files = visit.inside.lock().unwrap().files.clone();
        let texts = files
            .into_values()
            .map(|text| String::from_utf8(text).unwrap());
        let wish = texts.into_iter().find(|text| text.contains('|'));
        let form = header(visit, "x-app-form-id");
        // As the class app does on each page.
        let me = self
            .ask(visit, machine.as_str(), "GET /v1/me", "", "")
            .await;
        if status(&me) != "200" {
            return html(502, "We could not load your information.");
        }
        let mut body = format!("<p>{}</p>", self.says);
        if let Some((family, shows)) = wish.as_deref().and_then(|text| text.split_once('|')) {
            let path = format!("/v1/extras/{family}/note");
            if visit.request.method == Method::Post {
                let text = String::from_utf8(visit.request.body.clone()).unwrap();
                let text = text.split_once("text=").unwrap().1.replace('+', " ");
                let text = serde_json::json!({ "value": text }).to_string();
                let headers = format!(
                    "x-app-form-id: {form}\r\nx-app-step: 1\r\n\
                     Content-Type: application/json; charset=utf-8\r\n"
                );
                let line = format!("PUT {path}");
                let saved = self.ask(visit, machine.as_str(), &line, &headers, &text);
                let is_saved = status(&saved.await) == "200";
                return html(200, if is_saved { "it is saved" } else { "not saved" });
            }
            let line = format!("GET {path}");
            let note = self.ask(visit, machine.as_str(), &line, "", "").await;
            let note = note.rsplit("\r\n\r\n").next().unwrap_or_default();
            body.push_str(&format!("<p>{shows}</p><p>{note}</p>"));
        }
        html(200, &format!("{body}<p>form={form} </p>"))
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
        let fewer = |left: u8| left.checked_sub(1);
        if self.gives_up.fetch_update(SeqCst, SeqCst, fewer).is_ok() {
            return "HTTP/1.1 504 Gateway Timeout\r\nconnection: close\r\n\r\n".to_owned();
        }
        let (pass, length) = (header(visit, "x-app-pass"), body.len());
        let ask = format!(
            "{line} HTTP/1.1\r\nHost: data\r\nConnection: close\r\n{KEY_HEADER}: {DOORMAN}\r\n\
             {MACHINE_HEADER}: {machine}\r\nx-app-pass: {pass}\r\n{headers}\
             Content-Length: {length}\r\n\r\n{body}"
        );
        self.data.ask(ask.as_bytes()).await
    }
}

fn header<'a>(visit: &'a Visit<'_>, name: &str) -> &'a str {
    let mut headers = visit.request.headers.iter();
    let found = headers.find(|(known, _)| known == name);
    found.map(|(_, value)| value.as_str()).unwrap()
}

fn html(status: u16, body: &str) -> Page {
    Page {
        status,
        headers: vec![("content-type".into(), "text/html".into())],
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
