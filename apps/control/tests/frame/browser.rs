//! A browser for our own addresses: it keeps cookies for each host, follows redirects and reads HTML
//! with a real parser. It checks everything that must be true of every answer of ours.

use crate::stage::{HOST, Stage};
use control::frame::{FORM_ID, Frame, Outside, Settings, TestPerson};
use control::shell::site::Site;
use http::{HeaderValue, Method, Request, Response};
use scraper::{Html, Selector};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use yours_core::access::Role;
use yours_core::ports::live::{LiveStore, Session};
use yours_core::ports::system::{Clock, Ids};
use yours_core::secret::Secret;
use yours_testkit::build::person;
use yours_testkit::ledger::FakeLedger;

pub const APP: &str = "app.yours.test";
pub const TRY: &str = "try.yours.test";
pub const MANAGE: &str = "manage.yours.test";
/// Names come from outside, so one of them attacks.
pub const NASTY: &str = "\"'><script>steal()</script>&amp;<img src=x onerror=steal()>";

/// Other numbers than the router's, so that no two secrets are the same by accident.
pub struct Numbers(AtomicU64);

impl Default for Numbers {
    fn default() -> Self {
        Self(AtomicU64::new(1))
    }
}

impl Ids for Numbers {
    fn random(&self) -> [u8; 16] {
        let number = self.0.fetch_add(1, Ordering::Relaxed);
        (u128::from(number) | 0xf << 124).to_be_bytes()
    }
}

pub fn people() -> Vec<TestPerson> {
    [
        ("pupil-1", "Ana Mără", Role::Pupil),
        ("pupil-2", "Dorian O'Vale", Role::Pupil),
        ("parent-1", NASTY, Role::Parent),
    ]
    .map(|(id, name, role)| TestPerson {
        id: person(id),
        name: name.to_owned(),
        role,
        about: None,
    })
    .into()
}

/// One more pupil who can sign in.
pub fn pupil(id: &str, name: &str) -> TestPerson {
    TestPerson {
        id: person(id),
        name: name.to_owned(),
        role: Role::Pupil,
        about: None,
    }
}

pub struct Ours {
    pub stage: Stage,
    pub frame: Arc<Frame>,
    /// The rows of the stage, but the failures planned here hit only our page, and not the router.
    pub ledger: Arc<FakeLedger>,
    /// `None`: a stand-in that only says who asks.
    manage: Option<Arc<dyn Site>>,
}

impl Ours {
    pub async fn new() -> Arc<Self> {
        Self::with(|_| {}).await
    }

    pub async fn with(change: impl FnOnce(&mut Settings)) -> Arc<Self> {
        Self::with_pages(change, |_, _| None).await
    }

    /// With real pages on `manage`.
    pub async fn with_pages(
        change: impl FnOnce(&mut Settings),
        manage: impl FnOnce(&Stage, &Arc<Frame>) -> Option<Arc<dyn Site>>,
    ) -> Arc<Self> {
        Self::around(Stage::new().await, change, manage)
    }

    /// Our page in front of the router of this stage.
    pub fn around(
        stage: Stage,
        change: impl FnOnce(&mut Settings),
        manage: impl FnOnce(&Stage, &Arc<Frame>) -> Option<Arc<dyn Site>>,
    ) -> Arc<Self> {
        let ledger = Arc::new(stage.ledger.open_again());
        let outside = Outside {
            live: stage.watch.clone(),
            ledger: ledger.clone(),
            router: stage.router.clone(),
            clock: stage.clock.clone(),
            ids: Arc::new(Numbers::default()),
        };
        let mut settings = Settings::new("https", HOST, people());
        change(&mut settings);
        let frame = Arc::new(Frame::new(outside, settings));
        let manage = manage(&stage, &frame);
        Arc::new(Self {
            stage,
            frame,
            ledger,
            manage,
        })
    }

    pub fn browser(self: &Arc<Self>) -> Browser {
        Browser {
            ours: self.clone(),
            cookies: BTreeMap::new(),
            trail: Vec::new(),
            frames: BTreeMap::new(),
        }
    }

    async fn answer(&self, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        if request.headers()["host"] != MANAGE {
            return self.frame.answer(request).await;
        }
        if let Some(manage) = &self.manage {
            return manage.answer(request).await;
        }
        match self.frame.session(&request).await {
            Ok(session) => Response::new(format!("<b>{}</b>", session.person).into_bytes()),
            Err(answer) => *answer,
        }
    }
}

/// What a browser has open after the last redirect.
pub struct Shown {
    pub status: u16,
    pub host: String,
    pub path: String,
    pub policy: String,
    pub html: String,
}

pub struct Browser {
    pub ours: Arc<Ours>,
    /// By host. None of ours may be for more than one.
    pub cookies: BTreeMap<String, BTreeMap<String, String>>,
    /// Every address that a redirect went to.
    pub trail: Vec<String>,
    /// The addresses that each page of ours gave its frame here, the newest first.
    frames: BTreeMap<String, Vec<String>>,
}

impl Browser {
    pub fn get(&self, host: &str, path: &str) -> Request<Vec<u8>> {
        let request = Request::get(path).header("host", host);
        let mut request = request.body(vec![]).unwrap();
        let cookies: Vec<_> = match self.cookies.get(host) {
            Some(jar) => jar
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect(),
            None => vec![],
        };
        if !cookies.is_empty() {
            let cookies = cookies.join("; ").parse().unwrap();
            request.headers_mut().insert("cookie", cookies);
        }
        request
    }

    pub fn post(&self, host: &str, path: &str, fields: &[(&str, &str)]) -> Request<Vec<u8>> {
        let mut request = self.get(host, path);
        *request.method_mut() = Method::POST;
        let encoded =
            |text: &str| -> String { text.bytes().map(|b| format!("%{b:02X}")).collect() };
        let fields = fields.iter();
        let fields: Vec<_> = fields
            .map(|(name, value)| format!("{}={}", encoded(name), encoded(value)))
            .collect();
        *request.body_mut() = fields.join("&").into_bytes();
        let headers = request.headers_mut();
        headers.insert("origin", format!("https://{host}").parse().unwrap());
        let kind = HeaderValue::from_static("application/x-www-form-urlencoded");
        headers.insert("content-type", kind);
        request
    }

    pub async fn open(&mut self, host: &str, path: &str) -> Shown {
        self.send(self.get(host, path)).await
    }

    /// Follows redirects, as a browser does. After a form of ours it follows none to another address: our own
    /// `form-action 'self'` forbids that, also for a redirect. In Chromium the page then stays as it is, and
    /// nobody is told why.
    pub async fn send(&mut self, mut request: Request<Vec<u8>>) -> Shown {
        let is_form = request.method() == Method::POST;
        let is_from = request.headers().get("origin").cloned();
        for _ in 0..8 {
            let host = request.headers()["host"].to_str().unwrap().to_owned();
            let path = request.uri().to_string();
            let answer = self.ours.answer(request).await;
            assert_ne!(answer.status(), 501, "not built yet");
            self.take_cookies(&host, &answer);
            if host != MANAGE {
                self.assert_names_its_frames(format!("{host}{path}"), &answer);
            }
            if host != MANAGE || answer.status() != 200 || self.ours.manage.is_some() {
                assert_ours(&answer);
            }
            self.assert_no_secret(&answer);
            let Some(location) = answer.headers().get("location") else {
                return Shown {
                    status: answer.status().as_u16(),
                    host,
                    path,
                    policy: header(&answer, "content-security-policy"),
                    html: String::from_utf8(answer.into_body()).unwrap(),
                };
            };
            // With 302 and 307, a browser may send the form once more.
            assert_eq!(answer.status(), 303);
            let location = location.to_str().unwrap();
            let (to, path) = match location.strip_prefix("https://") {
                Some(rest) => rest.split_once('/').unwrap(),
                None => (host.as_str(), location.strip_prefix('/').unwrap()),
            };
            assert!([APP, TRY, MANAGE].contains(&to), "redirect to {location}");
            assert!(!path.starts_with(['/', '\\']), "redirect to {location}");
            let is_ours = is_from
                .as_ref()
                .is_some_and(|from| *from == *format!("https://{host}"));
            assert!(
                !(is_form && is_ours && to != host),
                "a browser stops here: the form may not go on to {location}"
            );
            self.trail.push(format!("{to}/{path}"));
            request = self.get(to, &format!("/{path}"));
        }
        panic!("too many redirects: {:#?}", self.trail);
    }

    fn take_cookies(&mut self, host: &str, answer: &Response<Vec<u8>>) {
        for cookie in answer.headers().get_all("set-cookie") {
            let cookie = cookie.to_str().unwrap();
            let mut parts = cookie.split(';').map(str::trim);
            let (name, value) = parts.next().unwrap().split_once('=').unwrap();
            let mut rest: Vec<_> = parts.map(str::to_lowercase).collect();
            let ends = rest.iter().any(|word| word == "max-age=0");
            // A browser refuses `__Host-` for more than one host, and without these three.
            assert!(name.starts_with("__Host-"), "{cookie}");
            rest.retain(|word| !word.starts_with("max-age=") && !word.starts_with("expires="));
            rest.sort();
            // `Lax`: on `localhost`, the way from `app` to `try` comes from another site.
            assert_eq!(rest, ["httponly", "path=/", "samesite=lax", "secure"]);
            let jar = self.cookies.entry(host.to_owned()).or_default();
            if ends {
                jar.remove(name);
            } else {
                jar.insert(name.to_owned(), value.to_owned());
            }
        }
    }

    /// After "back", a browser loads our page anew and gives its frame the address that it had before. So the policy names the new
    /// address first, and then those that the same page of ours gave its frame in this browser before: the newest eight, none that
    /// nobody has asked for yet, and no others at all. Without a policy, Firefox lets the app leave them (`evidence/browser`).
    fn assert_names_its_frames(&mut self, page: String, answer: &Response<Vec<u8>>) {
        let html = String::from_utf8_lossy(answer.body());
        let Some(source) = all(&html, "iframe", "src").pop() else {
            return;
        };
        let (new, _) = split(&source);
        let mut waiting = self.ours.stage.waiting.lock().unwrap();
        let known = self.frames.entry(page).or_default();
        known.retain(|address| !waiting.contains(address));
        known.truncate(8);
        known.insert(0, new.clone());
        waiting.insert(new);
        let policy = directives(&header(answer, "content-security-policy"));
        let named = known.iter().map(|address| format!("https://{address}"));
        // The frame in which somebody points at a place comes after them (spec 12, part 2).
        let named: Vec<_> = named
            .chain(all(&html, "[data-point]", "data-point"))
            .collect();
        assert_eq!(policy["frame-src"], named.join(" "));
    }

    /// What is in a cookie is nowhere else: not in the page, and not in an address. But the addresses of our frames are in a page
    /// anyway, and open nothing without the code or the cookie of their view.
    fn assert_no_secret(&self, answer: &Response<Vec<u8>>) {
        let html = String::from_utf8_lossy(answer.body());
        let location = header(answer, "location");
        let all = self.cookies.values().flatten();
        for (_, value) in all.filter(|(name, _)| !name.ends_with("frames")) {
            assert!(value.len() >= 32, "a cookie that can be guessed: {value}");
            assert!(!html.contains(value), "a cookie is in the page: {html}");
            assert!(!location.contains(value), "a cookie is in {location}");
        }
    }

    /// Opens the page, fills the form in and sends it.
    pub async fn submits(&mut self, path: &str, action: &str, fields: &[(&str, &str)]) -> Shown {
        let form = self.open(APP, path).await.form_id(action);
        let mut all = vec![(FORM_ID, form.as_str())];
        all.extend(fields);
        self.send(self.post(APP, action, &all)).await
    }

    pub async fn signs_in(&mut self, id: &str) -> Shown {
        self.submits("/", control::frame::SIGN_IN, &[("person", id)])
            .await
    }

    /// The session behind a cookie of this address, as the store knows it.
    pub async fn session(&self, host: &str) -> Option<Session> {
        let now = self.ours.stage.clock.now();
        for value in self.cookies.get(host)?.values() {
            let key = Secret::new(value.clone());
            let found = self.ours.stage.live.session(&key, now).await.unwrap();
            if found.is_some() {
                return found;
            }
        }
        None
    }

    pub async fn person(&self, host: &str) -> Option<String> {
        let session = self.session(host).await?;
        Some(session.person.to_string())
    }
}

impl Shown {
    pub fn parsed(&self) -> Html {
        Html::parse_document(&self.html)
    }

    /// The whole text, as a person reads it.
    pub fn text(&self) -> String {
        text(&self.html)
    }

    /// An attribute of everything that fits.
    pub fn all(&self, what: &str, attribute: &str) -> Vec<String> {
        all(&self.html, what, attribute)
    }

    pub fn has_frame(&self) -> bool {
        self.parsed().select(&selector("iframe")).next().is_some()
    }

    /// The hidden ID in the only form with this action.
    pub fn form_id(&self, action: &str) -> String {
        let field = format!("form[action=\"{action}\"][method=\"post\"] input[name=\"{FORM_ID}\"]");
        let found = self.all(&field, "value");
        assert_eq!(found.len(), 1, "{field} in {}", self.html);
        found[0].clone()
    }
}

/// The host of an address, and its path.
pub fn split(address: &str) -> (String, String) {
    let rest = address.strip_prefix("https://").unwrap();
    let (host, path) = rest.split_once('/').unwrap();
    (host.to_owned(), format!("/{path}"))
}

pub fn selector(what: &str) -> Selector {
    Selector::parse(what).unwrap()
}

pub fn all(html: &str, what: &str, attribute: &str) -> Vec<String> {
    let (page, what) = (Html::parse_document(html), selector(what));
    let found = page.select(&what);
    found
        .map(|one| one.attr(attribute).unwrap_or_default().to_owned())
        .collect()
}

pub fn text(html: &str) -> String {
    let page = Html::parse_document(html);
    let body = page.select(&selector("body")).next().unwrap();
    let words: Vec<_> = body.text().flat_map(str::split_whitespace).collect();
    words.join(" ")
}

pub fn header(answer: &Response<Vec<u8>>, name: &str) -> String {
    let mut values = answer.headers().get_all(name).iter();
    let value = values
        .next()
        .map(|value| value.to_str().unwrap().to_owned());
    assert!(values.next().is_none(), "{name} is there twice");
    value.unwrap_or_default()
}

pub fn directives(policy: &str) -> BTreeMap<String, String> {
    let parts = policy
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let mut found = BTreeMap::new();
    for part in parts {
        let (name, value) = part.split_once(' ').unwrap_or((part, ""));
        assert!(
            found
                .insert(name.to_owned(), value.trim().to_owned())
                .is_none()
        );
    }
    found
}

/// Nothing of ours loads anything or can be put into a frame. Only a page with the app in it has a script: one of
/// ours, with the nonce of this answer (spec 12, "How it works").
pub fn assert_ours(answer: &Response<Vec<u8>>) {
    let policy = header(answer, "content-security-policy");
    let words = directives(&policy);
    let word = |name: &str| words.get(name).map(String::as_str);
    assert_eq!(word("default-src"), Some("'none'"), "{policy}");
    assert_eq!(word("frame-ancestors"), Some("'none'"), "{policy}");
    assert_eq!(word("base-uri"), Some("'none'"), "{policy}");
    assert_eq!(word("form-action"), Some("'self'"), "{policy}");
    let html = String::from_utf8(answer.body().clone()).unwrap();
    let mut known = vec![
        "default-src",
        "frame-ancestors",
        "base-uri",
        "form-action",
        "style-src",
        "frame-src",
    ];
    if !all(&html, "iframe", "src").is_empty() {
        known.extend(["script-src", "connect-src"]);
        for nonce in all(&html, "script", "nonce") {
            let only = format!("'nonce-{nonce}'");
            assert_eq!(word("script-src"), Some(only.as_str()), "{policy}");
        }
        assert!([None, Some("'self'")].contains(&word("connect-src")));
    }
    assert!(
        words.keys().all(|name| known.contains(&name.as_str())),
        "{policy}"
    );
    let style = word("style-src").unwrap_or("'none'");
    assert!(style.starts_with('\'') && !style.contains(' '), "{policy}");
    assert_eq!(header(answer, "x-content-type-options"), "nosniff");
    assert_eq!(header(answer, "cache-control"), "no-store");
    // Not `no-referrer`: browsers would hide the origin of our own forms.
    assert_eq!(header(answer, "referrer-policy"), "same-origin");
    if !html.is_empty() {
        assert_eq!(header(answer, "content-type"), "text/html; charset=utf-8");
        assert_harmless(&html);
    }
}

/// No text from outside became markup, wherever it was put. The one script of ours has the nonce of our style, which
/// nobody outside knows, and stands only around the app.
pub fn assert_harmless(html: &str) {
    let page = Html::parse_document(html);
    let around_the_app = page.select(&selector("iframe")).next().is_some();
    let ours = all(html, "style", "nonce").pop();
    let mut scripts = 0;
    for one in page.select(&selector("*")) {
        let name = one.value().name();
        let nonce = one.attr("nonce").map(str::to_owned);
        if name == "script" && around_the_app && nonce.is_some() && nonce == ours {
            scripts += 1;
            assert_eq!((scripts, one.attr("src")), (1, None), "{html}");
            continue;
        }
        let bad = ["script", "img", "object", "embed", "base"];
        assert!(!bad.contains(&name), "<{name}> in {html}");
        for (attribute, _) in one.value().attrs() {
            assert!(!attribute.starts_with("on"), "{attribute} in {html}");
            assert!(attribute != "http-equiv", "{attribute} in {html}");
        }
    }
}

impl Browser {
    /// Asks for the first page there and follows the redirects, but not the one with the code. The
    /// last path is that one.
    pub async fn stops_before(&mut self, host: &str) -> Vec<String> {
        let mut paths = vec!["/".to_owned()];
        let mut at = host.to_owned();
        for _ in 0..8 {
            let answer = self.ours.answer(self.get(&at, paths.last().unwrap())).await;
            assert_ne!(answer.status(), 501, "not built yet");
            self.take_cookies(&at, &answer);
            let location = header(&answer, "location");
            let rest = location.strip_prefix("https://").unwrap();
            let (to, path) = rest.split_once('/').unwrap();
            at = to.to_owned();
            paths.push(format!("/{path}"));
            if to == host && path.contains('?') {
                return paths;
            }
        }
        panic!("no code came: {paths:?}");
    }
}
