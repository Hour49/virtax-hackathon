//! What a person does in a browser: sign in, open the app in its frame, sign out. Over a real socket, and as in a real
//! browser over the same one again. The computer remembers each closed connection for two minutes, also those to itself,
//! and has room for a limited number. Tests that ask in a loop with a new one each time have filled it, and then nothing on
//! the computer could connect any more.

use control::frame::{FORM_ID, SESSION_COOKIE, SIGN_IN};
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// One person at the address that the demo has printed.
pub struct Browser {
    pub public: SocketAddr,
    session: String,
    /// Nobody uses it right now. While somebody does, a second page gets a connection of its own.
    kept: Mutex<Option<TcpStream>>,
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

/// Sends this and reads one whole answer, and the connection if it stays open. `None`: it ended before the answer began.
async fn exchange(mut stream: TcpStream, ask: &str) -> Option<(String, Option<TcpStream>)> {
    // If that fails, there is no answer to read either.
    let _ = stream.write_all(ask.as_bytes()).await;
    let mut answer = Vec::new();
    let head = loop {
        if let Some(end) = answer.windows(4).position(|four| four == b"\r\n\r\n") {
            break end + 4;
        }
        match stream.read_buf(&mut answer).await {
            Ok(0) | Err(_) if answer.is_empty() => return None,
            read => assert_ne!(read.unwrap(), 0, "half an answer"),
        }
    };
    let text = String::from_utf8(answer[..head].to_vec()).unwrap();
    let length = text
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "));
    let whole = head
        + length
            .expect("an answer has a length")
            .parse::<usize>()
            .unwrap();
    while answer.len() < whole {
        let read = stream.read_buf(&mut answer).await.unwrap();
        assert_ne!(read, 0, "half an answer");
    }
    let stays = !text.contains("\r\nconnection: close\r\n");
    let answer = String::from_utf8(answer).unwrap();
    Some((answer, stays.then_some(stream)))
}

/// Somebody who comes once, on a connection of their own.
#[allow(
    dead_code,
    reason = "the test with real containers has only people who sign in"
)]
pub async fn get(public: SocketAddr, host: &str, path: &str, cookie: &str) -> String {
    let stream = TcpStream::connect(public).await.unwrap();
    let answer = exchange(stream, &page(host, path, cookie)).await;
    answer.expect("no answer").0
}

fn page(host: &str, path: &str, cookie: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}\r\n\r\n")
}

/// A form, as only a browser sends it: it says where the form comes from.
fn form_from(origin: &str, host: &str, path: &str, cookie: &str, body: &str) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}\r\nOrigin: {origin}\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// A form of ours, or of the app in its frame.
fn form(host: &str, path: &str, cookie: &str, body: &str) -> String {
    form_from(&format!("http://{host}"), host, path, cookie, body)
}

/// The value of the hidden field with the ID of the form.
fn form_id(page: &str) -> &str {
    between(
        between(page, &format!("name=\"{FORM_ID}\""), ">"),
        "value=\"",
        "\"",
    )
}

/// A value as a form sends it.
fn encoded(value: &str) -> String {
    let bytes = value.bytes().map(|byte| {
        if byte.is_ascii_alphanumeric() {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        }
    });
    bytes.collect()
}

/// The form of this page that goes there, with its hidden fields and these.
fn filled(page: &str, to: &str, fields: &[(&str, &str)]) -> String {
    let mut forms = page.split("<form").skip(1);
    let form = forms.find(|form| form.contains(&format!("action=\"{to}\"")));
    let form = form.unwrap_or_else(|| panic!("no form to {to} in {page}"));
    let form = form.split("</form>").next().unwrap();
    let hidden = form.split("<input").skip(1).map(|input| {
        let input = input.split('>').next().unwrap();
        assert!(input.contains("type=\"hidden\""), "{input}");
        (
            between(input, "name=\"", "\""),
            between(input, "value=\"", "\""),
        )
    });
    let all = hidden.chain(fields.iter().copied());
    let all = all.map(|(name, value)| format!("{name}={}", encoded(value)));
    all.collect::<Vec<_>>().join("&")
}

impl Browser {
    pub async fn sign_in(public: SocketAddr, person: &str) -> Self {
        let mut browser = Self {
            public,
            session: String::new(),
            kept: Mutex::default(),
        };
        let host = browser.host("app");
        let sign_in = browser.asks(&page(&host, "/", "")).await;
        let cookie = between(&sign_in, "set-cookie: ", ";");
        let body = format!("{FORM_ID}={}&person={person}", form_id(&sign_in));
        let answer = browser.asks(&form(&host, SIGN_IN, cookie, &body)).await;
        let session = between(&answer, &format!("{SESSION_COOKIE}="), ";");
        browser.session = format!("{SESSION_COOKIE}={session}");
        browser
    }

    /// On the connection of before, if it is free and still open. The server ends one that nobody has used for a while.
    async fn asks(&self, ask: &str) -> String {
        let kept = self.kept.lock().unwrap().take();
        let mut got = None;
        if let Some(stream) = kept {
            got = exchange(stream, ask).await;
        }
        if got.is_none() {
            let stream = TcpStream::connect(self.public).await.unwrap();
            got = exchange(stream, ask).await;
        }
        let (answer, stream) = got.expect("no answer");
        if stream.is_some() {
            *self.kept.lock().unwrap() = stream;
        }
        answer
    }

    pub fn host(&self, label: &str) -> String {
        format!("{label}.localhost:{}", self.public.port())
    }

    /// Our own page at `app`, `try` or `manage`.
    pub async fn our_page(&self, label: &str) -> String {
        self.asks(&page(&self.host(label), "/", &self.session))
            .await
    }

    pub async fn opens(&self) -> Frame {
        self.opens_at("app").await
    }

    /// `try` has the version that they try, in the same way.
    async fn opens_at(&self, label: &str) -> Frame {
        let around = self.our_page(label).await;
        let source = between(&around, "src=\"http://", "\"");
        let (address, path) = source.split_once('/').unwrap();
        let entered = self.asks(&page(address, &format!("/{path}"), "")).await;
        Frame {
            address: address.to_owned(),
            cookie: between(&entered, "set-cookie: ", ";").to_owned(),
        }
    }

    pub async fn in_frame(&self, frame: &Frame, path: &str) -> String {
        self.asks(&page(&frame.address, path, &frame.cookie)).await
    }

    /// Opens the app and goes to this page of it.
    pub async fn app_page(&self, path: &str) -> String {
        let frame = self.opens().await;
        self.in_frame(&frame, path).await
    }

    /// A page of the version that they try.
    pub async fn tried_page(&self, path: &str) -> String {
        let frame = self.opens_at("try").await;
        self.in_frame(&frame, path).await
    }

    /// A page on `manage`.
    pub async fn manage(&self, path: &str) -> String {
        self.asks(&page(&self.host("manage"), path, &self.session))
            .await
    }

    /// Looks at `/` on `manage` until there is a way to this address, as a link or a form.
    pub async fn waits_for(&self, to: &str) -> String {
        let (link, form) = (format!("href=\"{to}\""), format!("action=\"{to}\""));
        let mut page = String::new();
        let looks = async {
            while !page.contains(&link) && !page.contains(&form) {
                page = self.manage("/").await;
                tokio::task::yield_now().await;
            }
        };
        // Only there so that a fault ends the test.
        let found = tokio::time::timeout(Duration::from_secs(60), looks).await;
        assert!(found.is_ok(), "no way to {to} in {page}");
        page
    }

    /// Sends the form of this page on `manage` that goes there, with its hidden fields and these.
    pub async fn sends(&self, page: &str, to: &str, fields: &[(&str, &str)]) -> String {
        let origin = format!("http://{}", self.host("manage"));
        self.sends_from(&origin, page, to, fields).await
    }

    /// What our script shows in the panel beside the app. `more` stands behind the address of the frame, with its `&`.
    #[allow(dead_code, reason = "the test with real containers uses the pages")]
    pub async fn panel(&self, more: &str) -> String {
        let around = self.our_page("app").await;
        let view = between(&around, "src=\"http://", ".");
        self.asks(&page(
            &self.host("app"),
            &format!("/wish?view={view}{more}"),
            &self.session,
        ))
        .await
    }

    /// Types a wish into this form of the panel and sends it.
    #[allow(dead_code, reason = "the test with real containers uses the pages")]
    pub async fn wishes_in(&self, panel: &str, words: &str) -> String {
        let host = self.host("app");
        let body = filled(panel, "/wish", &[("words", words)]);
        self.asks(&form(&host, "/wish", &self.session, &body)).await
    }

    /// The same, if another website had the form.
    pub async fn sends_from(
        &self,
        origin: &str,
        page: &str,
        to: &str,
        fields: &[(&str, &str)],
    ) -> String {
        let body = filled(page, to, fields);
        let host = self.host("manage");
        self.asks(&form_from(origin, &host, to, &self.session, &body))
            .await
    }

    /// Types a wish into the form and sends it.
    pub async fn wishes(&self, words: &str) -> String {
        let page = self.manage("/").await;
        self.sends(&page, "/wish", &[("words", words)]).await
    }

    /// `/trial/yes` or `/trial/no`: opens the question, and presses its button.
    pub async fn decides(&self, answer: &str) -> String {
        let page = self.manage(answer).await;
        self.sends(&page, answer, &[]).await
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
        self.asks(&self::form(&frame.address, &to, &frame.cookie, &body))
            .await
    }

    #[allow(dead_code, reason = "only the test with real containers comes back")]
    pub async fn signs_out(self) {
        let page = self.our_page("app").await;
        let (_, form) = page.split_once("action=\"/sign-out\"").unwrap();
        let body = format!("{FORM_ID}={}", form_id(form));
        let host = self.host("app");
        let answer = self
            .asks(&self::form(&host, "/sign-out", &self.session, &body))
            .await;
        assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
    }
}
