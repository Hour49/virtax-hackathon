//! What a person does in a browser: sign in, open the app in its frame, sign out. Over a real socket.

use control::frame::{FORM_ID, SESSION_COOKIE, SIGN_IN};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// One person at the address that the demo has printed.
pub struct Browser {
    pub public: SocketAddr,
    session: String,
}

/// The app in its frame.
pub struct Frame {
    address: String,
    cookie: String,
}

pub fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let rest = text.split_once(before);
    let found = rest.and_then(|(_, rest)| rest.split_once(after));
    found.unwrap_or_else(|| panic!("no {before:?} in {text}")).0
}

pub async fn send(public: SocketAddr, ask: String) -> String {
    let mut stream = TcpStream::connect(public).await.unwrap();
    stream.write_all(ask.as_bytes()).await.unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.unwrap();
    String::from_utf8(answer).unwrap()
}

pub async fn get(public: SocketAddr, host: &str, path: &str, cookie: &str) -> String {
    let ask = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookie}\r\n\r\n"
    );
    send(public, ask).await
}

/// A form of ours, or of the app in its frame.
async fn post(public: SocketAddr, host: &str, path: &str, cookie: &str, body: &str) -> String {
    let ask = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookie}\r\n\
         Origin: http://{host}\r\nContent-Type: application/x-www-form-urlencoded\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    send(public, ask).await
}

/// The value of the hidden field with the ID of the form.
fn form_id(page: &str) -> &str {
    between(
        between(page, &format!("name=\"{FORM_ID}\""), ">"),
        "value=\"",
        "\"",
    )
}

impl Browser {
    pub async fn sign_in(public: SocketAddr, person: &str) -> Self {
        let host = format!("app.localhost:{}", public.port());
        let page = get(public, &host, "/", "").await;
        let cookie = between(&page, "set-cookie: ", ";").to_owned();
        let body = format!("{FORM_ID}={}&person={person}", form_id(&page));
        let answer = post(public, &host, SIGN_IN, &cookie, &body).await;
        let session = between(&answer, &format!("{SESSION_COOKIE}="), ";");
        let session = format!("{SESSION_COOKIE}={session}");
        Self { public, session }
    }

    pub fn host(&self, label: &str) -> String {
        format!("{label}.localhost:{}", self.public.port())
    }

    /// Our own page at `app`, `try` or `manage`.
    pub async fn our_page(&self, label: &str) -> String {
        get(self.public, &self.host(label), "/", &self.session).await
    }

    pub async fn opens(&self) -> Frame {
        let page = self.our_page("app").await;
        let source = between(&page, "src=\"http://", "\"");
        let (address, path) = source.split_once('/').unwrap();
        let entered = get(self.public, address, &format!("/{path}"), "").await;
        Frame {
            address: address.to_owned(),
            cookie: between(&entered, "set-cookie: ", ";").to_owned(),
        }
    }

    pub async fn in_frame(&self, frame: &Frame, path: &str) -> String {
        get(self.public, &frame.address, path, &frame.cookie).await
    }

    /// Opens the app and goes to this page of it.
    pub async fn app_page(&self, path: &str) -> String {
        let frame = self.opens().await;
        self.in_frame(&frame, path).await
    }

    /// Fills in the form of this page that has this button.
    #[allow(
        dead_code,
        reason = "only the test with real containers saves something"
    )]
    pub async fn saves(&self, path: &str, button: &str, fields: &str) -> String {
        let frame = self.opens().await;
        let page = self.in_frame(&frame, path).await;
        let mut forms = page.split("<form").skip(1);
        let form = forms.find(|form| form.contains(button)).unwrap();
        let body = format!("{FORM_ID}={}&{fields}", form_id(form));
        let to = between(form, "action=\"", "\"").replace("&amp;", "&");
        post(self.public, &frame.address, &to, &frame.cookie, &body).await
    }

    #[allow(dead_code, reason = "only the test with real containers comes back")]
    pub async fn signs_out(self) {
        let page = self.our_page("app").await;
        let (_, form) = page.split_once("action=\"/sign-out\"").unwrap();
        let body = format!("{FORM_ID}={}", form_id(form));
        let host = self.host("app");
        let answer = post(self.public, &host, "/sign-out", &self.session, &body).await;
        assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
    }
}
