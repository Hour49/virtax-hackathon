//! What all our answers have: the protection, the cookies and the short pages.

use super::html::{escape, on_top, outside};
use super::{Answer, FORM_ID, Frame};
use http::{HeaderValue, Response, StatusCode};

/// What one of our pages is made of. `title` and the texts are escaped here, `body` is markup.
pub(super) struct Page<'a> {
    pub status: StatusCode,
    pub title: &'a str,
    pub body: String,
    /// The only addresses that a frame in it may show, with spaces in between.
    pub frames: Option<&'a str>,
    /// The only script in it. It is a part of our program, and it may ask nobody but its own address.
    pub script: Option<&'static str>,
}

/// `nonce` is a new random word for each page.
pub(super) fn page(nonce: &str, page: &Page<'_>) -> Answer {
    page_with(nonce, page, "", None)
}

/// `style` comes after that of all our pages. `sentence` is text.
fn page_with(nonce: &str, page: &Page<'_>, style: &'static str, sentence: Option<&str>) -> Answer {
    let body = sentence.map_or_else(String::new, on_top) + &page.body;
    let (script, may_ask) = match page.script {
        Some(text) => (
            format!("<script nonce=\"{}\">{text}</script>", escape(nonce)),
            format!("; script-src 'nonce-{nonce}'; connect-src 'self'"),
        ),
        None => <(String, String)>::default(),
    };
    let html = outside(page.title, nonce, style, &(body + &script));
    let mut answer = Response::new(html.into_bytes());
    *answer.status_mut() = page.status;
    let frames = page.frames.unwrap_or("'none'");
    let policy = format!(
        "default-src 'none'; style-src 'nonce-{nonce}'; frame-src {frames}; form-action 'self'; \
         base-uri 'none'; frame-ancestors 'none'{may_ask}"
    );
    answer.headers_mut().insert(
        "content-type",
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    protect(answer, &policy)
}

impl Frame {
    pub(super) fn page(&self, it: &Page<'_>) -> Answer {
        self.page_with(it, "")
    }

    pub(super) fn page_with(&self, it: &Page<'_>, style: &'static str) -> Answer {
        let sentence = self.settings.sentence.as_deref();
        page_with(&self.random(), it, style, sentence)
    }

    /// A short page without a frame, with the way back.
    pub(super) fn says(&self, status: StatusCode, title: &str, text: &str) -> Box<Answer> {
        let body = format!(
            "<main><h1>{}</h1><p>{}</p><p><a class=\"button main\" href=\"/\">Open the first page</a></p></main>",
            escape(title),
            escape(text)
        );
        Box::new(self.page(&Page {
            status,
            title,
            body,
            frames: None,
            script: None,
        }))
    }

    pub(super) fn nothing_here(&self) -> Box<Answer> {
        self.says(
            StatusCode::NOT_FOUND,
            "There is no such page",
            "The address may be wrong or out of date.",
        )
    }

    /// The reason is for the log only.
    pub(super) fn failed(&self, error: &dyn std::fmt::Display) -> Box<Answer> {
        let text =
            "Please try again in a moment. We don't know whether you are signed in or out now.";
        self.failed_and_says(error, text)
    }

    pub(super) fn failed_and_says(&self, error: &dyn std::fmt::Display, text: &str) -> Box<Answer> {
        tracing::error!(%error, "a page of ours failed");
        let title = "Something went wrong on our side";
        self.says(StatusCode::BAD_GATEWAY, title, text)
    }
}

pub(super) fn protect(mut answer: Answer, policy: &str) -> Answer {
    let policy = HeaderValue::from_str(policy).unwrap_or(HeaderValue::from_static(
        "default-src 'none'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
    ));
    let headers = answer.headers_mut();
    headers.insert("content-security-policy", policy);
    for (name, value) in [
        // The address of the frame has a code in it that works once.
        ("cache-control", "no-store"),
        // Not `no-referrer`: browsers would hide the origin of our own forms.
        ("referrer-policy", "same-origin"),
        ("x-content-type-options", "nosniff"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    answer
}

/// With 303, a browser never sends a form a second time. `location` is one of ours, in plain ASCII.
pub(super) fn see(location: &str) -> Answer {
    let mut answer = Response::new(Vec::new());
    *answer.status_mut() = StatusCode::SEE_OTHER;
    let location = HeaderValue::from_str(location).unwrap_or(HeaderValue::from_static("/"));
    answer.headers_mut().insert("location", location);
    let policy = "default-src 'none'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";
    protect(answer, policy)
}

/// `Lax` and not `Strict`: on `localhost`, the way from `app` to `try` comes from another site.
pub(super) fn set_cookie(answer: &mut Answer, name: &str, value: &str, life: Option<u64>) {
    let life = life.map(|life| format!("; Max-Age={life}"));
    let cookie = format!(
        "{name}={value}; Path=/; Secure; HttpOnly; SameSite=Lax{}",
        life.unwrap_or_default()
    );
    if let Ok(cookie) = HeaderValue::from_str(&cookie) {
        answer.headers_mut().append("set-cookie", cookie);
    }
}

pub(super) fn hidden(form: &str) -> String {
    let form = escape(form);
    format!("<input type=\"hidden\" name=\"{FORM_ID}\" value=\"{form}\">")
}
