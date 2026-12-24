//! The kept pages in their closed frames, each on a random address of its own (spec 03, "Two pages side by
//! side"). A version wrote them, so nothing here is on `manage`.

use crate::frame::inside;
use crate::router::{address, cookie, is_a_path, single};
use crate::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{HeaderMap, HeaderValue, Method, Request, Response, StatusCode};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use yours_core::ids::{BuildHash, FormId, UpdateId, VersionId};
use yours_core::ports::kept_pages::{KeptPage, KeptPages};
use yours_core::ports::system::{Clock, Ids};
use yours_core::secret::Secret;
use yours_core::time::Time;

/// The words in `sandbox`, for the frame and in the policy of the page. No scripts and no forms. With
/// `allow-same-origin` the page has its own random address, so the cookie for its style files works.
pub const SANDBOX: &str = "allow-same-origin";

const COOKIE: &str = "__Host-kept-page";
const ENTER: &str = "/_enter?code=";

/// Everything that they reach outside of themselves.
#[derive(Clone)]
pub struct Outside {
    pub kept: Arc<dyn KeptPages>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// Every address that is none of these pages goes there: the router.
    pub router: Arc<dyn Site>,
}

#[derive(Debug, Clone)]
pub struct Settings {
    /// As in the settings of the router.
    pub scheme: String,
    pub host: String,
    /// How long the code works that opens a page. (guess)
    pub code_life: Duration,
    /// How long an address is there. A page that is open stays open after it. (guess)
    pub life: Duration,
    /// So many addresses at once. One more ends the oldest. (guess)
    pub most: usize,
}

impl Settings {
    pub fn new(scheme: &str, host: &str) -> Self {
        Self {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            code_life: Duration::from_secs(60),
            life: Duration::from_secs(10 * 60),
            most: 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
}

/// One page of those that are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Which {
    pub update: UpdateId,
    pub version: VersionId,
    pub build: BuildHash,
    /// Its place in `Differs::pairs`.
    pub pair: usize,
    pub side: Side,
}

/// For a frame on our page.
#[derive(Debug, Clone)]
pub struct Address {
    /// With the scheme and without a slash at the end. `frame-src` names it.
    pub origin: String,
    /// The path and query to open first. The code in it works once.
    pub enter: Secret<String>,
}

/// One address that somebody got.
struct Given {
    host: String,
    which: Which,
    /// `None`: it was used.
    code: Option<Secret<String>>,
    code_until: Time,
    cookie: Secret<String>,
    until: Time,
}

/// It stands before the router. It remembers only which page an address is for, and reads the page again for
/// each request: when an update is cleared up, nothing of it can be opened any more.
pub struct ShownPages {
    outside: Outside,
    settings: Settings,
    /// Oldest first.
    given: Mutex<VecDeque<Given>>,
}

/// What a request with the right code or cookie is for.
struct Asked {
    which: Which,
    /// It came with the code.
    code: Option<Secret<String>>,
}

/// Why there is no page.
enum No {
    Refused,
    NotHere,
    Failed,
}

impl ShownPages {
    pub fn new(outside: Outside, settings: Settings) -> Self {
        Self {
            outside,
            settings,
            given: Mutex::default(),
        }
    }

    /// A new address for this page. Whoever asks has made sure that it is the owner who will see it.
    pub fn address(&self, which: Which) -> Address {
        let random = || FormId::random(self.outside.ids.as_ref()).to_string();
        let host = format!("{}.{}", random(), self.settings.host);
        let (code, cookie) = (Secret::new(random()), Secret::new(random()));
        let address = Address {
            origin: format!("{}://{host}", self.settings.scheme),
            enter: Secret::new(format!("{ENTER}{}", code.expose())),
        };
        let now = self.outside.clock.now();
        let mut given = self.given(now);
        given.push_back(Given {
            host,
            which,
            code: Some(code),
            code_until: now.plus(self.settings.code_life.as_secs()),
            cookie,
            until: now.plus(self.settings.life.as_secs()),
        });
        while given.len() > self.settings.most {
            given.pop_front();
        }
        address
    }

    /// Those that still work.
    fn given(&self, now: Time) -> MutexGuard<'_, VecDeque<Given>> {
        let given = self.given.lock();
        let mut given = given.unwrap_or_else(PoisonError::into_inner);
        given.retain(|one| now < one.until);
        given
    }

    /// Something about the address that this request is for. `None`: it is none of ours.
    fn at<T>(&self, host: &str, look: impl FnOnce(&mut Given, Time) -> T) -> Option<T> {
        let now = self.outside.clock.now();
        let mut given = self.given(now);
        let one = given.iter_mut().find(|one| one.host == host)?;
        Some(look(one, now))
    }

    fn is_ours(&self, head: &Parts) -> bool {
        let host = single(&head.headers, "host");
        is_a_path(&head.uri) && host.is_ok_and(|host| self.at(host, |_, _| ()).is_some())
    }

    async fn page(&self, host: &str, request: &Request<Vec<u8>>, asked: Asked) -> Answer {
        let kept = self.read(&asked.which).await;
        let page = match kept {
            Ok(page) => page,
            Err(no) => return says(&no),
        };
        if let Some(code) = asked.code {
            // Only now, so that a failure of ours doesn't use it up.
            let cookie = self.at(host, |one, _| {
                one.code.take_if(|known| known.expose() == code.expose())?;
                Some(one.cookie.clone())
            });
            return match cookie.flatten() {
                Some(cookie) => enters(&cookie, &page),
                None => says(&No::Refused),
            };
        }
        if request.method() != Method::GET {
            return says(&No::NotHere);
        }
        let path = request.uri().path_and_query().map(|path| path.as_str());
        let path = path.unwrap_or_default();
        if path == page.address.as_str() {
            return file(page.html, "text/html; charset=utf-8");
        }
        let mut styles = page.styles.into_iter();
        match styles.find(|(address, _)| address.as_str() == path) {
            Some((_, style)) => file(style, "text/css; charset=utf-8"),
            None => says(&No::NotHere),
        }
    }

    async fn read(&self, which: &Which) -> Result<KeptPage, No> {
        let kept = self.outside.kept.kept(&which.update, &which.version).await;
        let kept = kept.map_err(|error| {
            tracing::error!(%error, "a kept page can't be shown");
            No::Failed
        })?;
        // The next try has pages of its own.
        let kept = kept.filter(|kept| kept.build == which.build);
        let mut pairs = kept.ok_or(No::NotHere)?.differs.pairs.into_iter();
        let pair = pairs.nth(which.pair).ok_or(No::NotHere)?;
        Ok(match which.side {
            Side::Old => pair.old,
            Side::New => pair.new,
        })
    }

    /// Whatever it is, the browser may do nothing with it but show it. Only our own page may be around it.
    fn closed(&self, mut answer: Answer) -> Answer {
        let Settings { scheme, host, .. } = &self.settings;
        let policy = format!(
            "default-src 'none'; style-src 'self' 'unsafe-inline'; img-src data:; form-action 'none'; \
             base-uri 'none'; frame-ancestors {scheme}://manage.{host}; sandbox {SANDBOX}"
        );
        let policy = HeaderValue::from_str(&policy).unwrap_or(HeaderValue::from_static(
            "default-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox",
        ));
        let headers = answer.headers_mut();
        headers.insert("content-security-policy", policy);
        for (name, value) in [
            ("connection-allowlist", "(response-origin); redirects=allow"),
            ("referrer-policy", "no-referrer"),
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        answer
    }
}

type Answer = Response<Vec<u8>>;

/// Only a frame opens the page, and only the page opens its style files. Old browsers don't say what they want.
fn is_for_a_frame(headers: &HeaderMap) -> bool {
    !headers.contains_key("sec-fetch-dest")
        || single(headers, "sec-fetch-dest").is_ok_and(|what| ["iframe", "style"].contains(&what))
}

impl Given {
    fn asked(&self, request: &Request<Vec<u8>>, now: Time) -> Option<Asked> {
        if !is_for_a_frame(request.headers()) {
            return None;
        }
        let path = request.uri().path_and_query()?.as_str();
        let code = match path.strip_prefix(ENTER) {
            Some(code) => {
                let known = self.code.as_ref().filter(|_| now < self.code_until)?;
                let fits = known.expose() == code && request.method() == Method::GET;
                Some(fits.then(|| known.clone())?)
            }
            None => {
                let its = cookie(request.headers(), COOKIE)?;
                (its == self.cookie.expose()).then_some(None)?
            }
        };
        Some(Asked {
            which: self.which.clone(),
            code,
        })
    }
}

/// To the address that the page had, so that its style files are found.
fn enters(cookie: &Secret<String>, page: &KeptPage) -> Answer {
    // As in the router: the page around it can be another site for a browser.
    let cookie = format!(
        "{COOKIE}={}; Path=/; Secure; HttpOnly; SameSite=None; Partitioned",
        cookie.expose()
    );
    let values = HeaderValue::from_str(&cookie)
        .and_then(|cookie| Ok((cookie, HeaderValue::from_str(page.address.as_str())?)));
    let Ok((cookie, address)) = values else {
        return says(&No::Failed);
    };
    let mut answer = Response::new(vec![]);
    *answer.status_mut() = StatusCode::SEE_OTHER;
    let headers = answer.headers_mut();
    headers.insert("set-cookie", cookie);
    headers.insert("location", address);
    answer
}

fn file(text: String, kind: &'static str) -> Answer {
    let mut answer = Response::new(text.into_bytes());
    let headers = answer.headers_mut();
    headers.insert("content-type", HeaderValue::from_static(kind));
    answer
}

/// A page of ours in the frame.
fn says(no: &No) -> Answer {
    let (status, title, text) = match no {
        No::Refused => (
            StatusCode::FORBIDDEN,
            "This page can't be opened again",
            "Its address works once, and only inside our page. Please load the page around it again.",
        ),
        No::NotHere => (
            StatusCode::NOT_FOUND,
            "This page was not kept",
            "Only the two pages that you compare are here, so their links lead nowhere. To see them again, \
             load the page around this one again.",
        ),
        No::Failed => (
            StatusCode::BAD_GATEWAY,
            "We can't show you this page now",
            "Please load the page around it again in a moment.",
        ),
    };
    let html = inside(title, &format!("<h1>{title}</h1><p>{text}</p>"));
    let mut answer = file(html, "text/html; charset=utf-8");
    *answer.status_mut() = status;
    answer
}

impl Site for ShownPages {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        let asked = address(&request).ok().and_then(|host| {
            let asked = self.at(host, |one, now| one.asked(&request, now))?;
            Some((host.to_owned(), asked))
        });
        let Some((host, asked)) = asked else {
            return self.outside.router.answer(request);
        };
        Box::pin(async move {
            let answer = match asked {
                Some(asked) => self.page(&host, &request, asked).await,
                None => says(&No::Refused),
            };
            self.closed(answer)
        })
    }

    fn before_the_body(&self, head: &Parts) -> Option<Response<Vec<u8>>> {
        if self.is_ours(head) {
            return None;
        }
        self.outside.router.before_the_body(head)
    }

    fn in_place_of_an_answer(&self, head: &Parts, why: NoAnswer) -> Response<Vec<u8>> {
        if !self.is_ours(head) {
            return self.outside.router.in_place_of_an_answer(head, why);
        }
        let mut answer = says(&No::Failed);
        *answer.status_mut() = why.status();
        let close = HeaderValue::from_static("close");
        answer.headers_mut().insert("connection", close);
        self.closed(answer)
    }
}
