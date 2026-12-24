//! What a person does in a browser: sign in, open the app in its frame, sign out. Over a real socket.

use control::frame::{FORM_ID, SESSION_COOKIE, SIGN_IN};
use std::net::SocketAddr;
use std::time::Duration;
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
    let origin = format!("http://{host}");
    post_from(&origin, public, host, path, cookie, body).await
}

/// Only a browser says where a form comes from.
async fn post_from(
    origin: &str,
    public: SocketAddr,
    host: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> String {
    let ask = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nCookie: {cookie}\r\n\
         Origin: {origin}\r\nContent-Type: application/x-www-form-urlencoded\r\n\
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
        self.opens_at("app").await
    }

    /// `try` has the version that they try, in the same way.
    async fn opens_at(&self, label: &str) -> Frame {
        let page = self.our_page(label).await;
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

    /// A page of the version that they try.
    pub async fn tried_page(&self, path: &str) -> String {
        let frame = self.opens_at("try").await;
        self.in_frame(&frame, path).await
    }

    /// A page on `manage`.
    pub async fn manage(&self, path: &str) -> String {
        get(self.public, &self.host("manage"), path, &self.session).await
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

    /// The same, if another website had the form.
    pub async fn sends_from(
        &self,
        origin: &str,
        page: &str,
        to: &str,
        fields: &[(&str, &str)],
    ) -> String {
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
        let body = all.collect::<Vec<_>>().join("&");
        let host = self.host("manage");
        post_from(origin, self.public, &host, to, &self.session, &body).await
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
