//! A person with a browser, at the public address of a program that really listens.

use control::frame::{FORM_ID, SIGN_IN};
use std::net::SocketAddr;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub struct Browser {
    pub address: SocketAddr,
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let rest = text.split_once(before);
    let found = rest.and_then(|(_, rest)| rest.split_once(after));
    found.unwrap_or_else(|| panic!("no {before:?} in {text}")).0
}

impl Browser {
    fn app(&self) -> String {
        format!("app.localhost:{}", self.address.port())
    }

    async fn ask(&self, line: &str, host: &str, cookie: &str, form: &str) -> String {
        let request = format!(
            "{line} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nCookie: {cookie}\r\n\
             Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{form}",
            form.len()
        );
        let mut browser = TcpStream::connect(self.address).await.unwrap();
        browser.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        browser.read_to_string(&mut answer).await.unwrap();
        answer
    }

    /// The cookie of the session, which is in the live database from then on.
    pub async fn signs_in(&self, person: &str) -> String {
        let page = self.ask("GET /", &self.app(), "", "").await;
        let browser = between(&page, "set-cookie: ", ";");
        let form = between(&page, &format!("name=\"{FORM_ID}\" value=\""), "\"");
        let form = format!("{FORM_ID}={form}&person={person}");
        let line = format!("POST {SIGN_IN}");
        let answer = self.ask(&line, &self.app(), browser, &form).await;
        between(&answer, "set-cookie: ", ";").to_owned()
    }

    /// Our page, and then this page of the app in its frame, from the machine that the person has.
    pub async fn opens(&self, session: &str, path: &str) -> String {
        let page = self.tries(session, path).await;
        page.unwrap_or_else(|(page, _)| panic!("our page around the app did not come: {page}"))
    }

    /// The same. `Err`: what came in the place of our page or of the way into its frame, and when that one request began.
    pub async fn tries(&self, session: &str, path: &str) -> Result<String, (String, Instant)> {
        let began = Instant::now();
        let page = self.ask("GET /", &self.app(), session, "").await;
        if !page.starts_with("HTTP/1.1 200") {
            return Err((page, began));
        }
        let frame = between(&page, "src=\"http://", "\"");
        let (host, enter) = frame.split_once('/').unwrap();
        let began = Instant::now();
        let entered = self.ask(&format!("GET /{enter}"), host, "", "").await;
        if !entered.starts_with("HTTP/1.1 303") {
            return Err((entered, began));
        }
        let cookie = between(&entered, "set-cookie: ", ";");
        Ok(self.ask(&format!("GET {path}"), host, cookie, "").await)
    }
}
