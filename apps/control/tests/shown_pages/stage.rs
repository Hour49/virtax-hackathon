//! One kept pair, a stand-in for the router, and requests as a browser sends them.

use control::manage::updates::shown::{Address, Outside, Settings, ShownPages, Side, Which};
use control::shell::site::{Answered, NoAnswer, Site};
use http::request::Parts;
use http::{Method, Request, Response};
use std::sync::{Arc, Mutex};
use yours_core::formats::Route;
use yours_core::ids::{BuildHash, Hash};
use yours_core::ports::kept_pages::{Differs, KeptPage, KeptPages, PagePair, SideBySide};
use yours_testkit::build::{school_time, update, version};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::run;
use yours_testkit::system::{FakeClock, FakeIds};

pub const OLD: &str =
    "<!doctype html><link rel=stylesheet href=/style.css?v=1><script>steal()</script>old";
pub const NEW: &str = "<!doctype html><link rel=stylesheet href=/style.css?v=1>new \u{1f642}";

/// It notes who asked, and says 418 to everybody.
#[derive(Default)]
pub struct Router(pub Mutex<Vec<String>>);

impl Router {
    fn note(&self, what: &str, host: &str) -> Response<Vec<u8>> {
        self.0.lock().unwrap().push(format!("{what} {host}"));
        let mut answer = Response::new(vec![]);
        *answer.status_mut() = http::StatusCode::IM_A_TEAPOT;
        answer
    }
}

fn host(headers: &http::HeaderMap) -> &str {
    headers["host"].to_str().unwrap()
}

impl Site for Router {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        let what = format!("{} {}", request.method(), request.uri());
        let answer = self.note(&what, host(request.headers()));
        Box::pin(async { answer })
    }

    fn before_the_body(&self, head: &Parts) -> Option<Response<Vec<u8>>> {
        Some(self.note("before the body", host(&head.headers)))
    }

    fn in_place_of_an_answer(&self, head: &Parts, _: NoAnswer) -> Response<Vec<u8>> {
        self.note("in place of an answer", host(&head.headers))
    }
}

pub struct Stage {
    pub kept: Arc<FakeKeptPages>,
    pub clock: Arc<FakeClock>,
    pub router: Arc<Router>,
    pub pages: ShownPages,
}

pub fn build(number: u8) -> BuildHash {
    BuildHash(Hash::of(&[number]))
}

pub fn which(side: Side) -> Which {
    Which {
        update: update("first"),
        version: version("steps"),
        build: build(1),
        pair: 0,
        side,
    }
}

pub fn page(address: &str, html: &str) -> KeptPage {
    let route = |text: &str| Route::new(text).unwrap();
    KeptPage {
        address: route(address),
        html: html.to_owned(),
        styles: [
            (route("/style.css?v=1"), "p{color:red}".to_owned()),
            (route("/more/base.css"), String::new()),
        ]
        .into(),
    }
}

pub fn kept(number: u8) -> SideBySide {
    SideBySide {
        update: update("first"),
        version: version("steps"),
        build: build(number),
        differs: Differs {
            pairs: vec![PagePair {
                place: "journey check, step 1".to_owned(),
                old: page("/messages?of=me", OLD),
                new: page("/messages/new", NEW),
                in_pieces: false,
            }],
            left_out: vec![],
            in_pieces: false,
        },
    }
}

impl Stage {
    pub fn new() -> Self {
        Self::with(|_| {})
    }

    pub fn with(change: impl FnOnce(&mut Settings)) -> Self {
        let kept = Arc::new(FakeKeptPages::default());
        run(kept.keep(&self::kept(1))).unwrap();
        let clock = Arc::new(FakeClock::new(school_time()));
        let router = Arc::new(Router::default());
        let outside = Outside {
            kept: kept.clone(),
            clock: clock.clone(),
            ids: Arc::new(FakeIds::default()),
            router: router.clone(),
        };
        let mut settings = Settings::new("https", "yours.test:8443");
        change(&mut settings);
        Self {
            pages: ShownPages::new(outside, settings),
            kept,
            clock,
            router,
        }
    }

    pub fn answers(&self, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
        run(self.pages.answer(request))
    }

    /// As a frame asks for it.
    pub fn asks(&self, host: &str, path: &str, cookie: &str) -> Response<Vec<u8>> {
        self.answers(get(host, path, cookie))
    }

    /// Opens the address with its code. The cookie as the browser sends it, and where it goes then.
    pub fn enters(&self, address: &Address) -> (String, String) {
        let answer = self.asks(host_of(address), address.enter.expose(), "");
        assert_eq!(answer.status(), 303);
        let cookie = value(&answer, "set-cookie");
        let cookie = cookie.split(';').next().unwrap().to_owned();
        (cookie, value(&answer, "location"))
    }

    pub fn asked_the_router(&self) -> Vec<String> {
        std::mem::take(&mut *self.router.0.lock().unwrap())
    }
}

pub fn get(host: &str, path: &str, cookie: &str) -> Request<Vec<u8>> {
    let request = Request::get(path).header("host", host);
    let request = request.header("cookie", cookie);
    request.body(vec![]).unwrap()
}

pub fn with_method(mut request: Request<Vec<u8>>, method: Method) -> Request<Vec<u8>> {
    *request.method_mut() = method;
    request
}

pub fn host_of(address: &Address) -> &str {
    address.origin.strip_prefix("https://").unwrap()
}

/// `""` if it is not there.
pub fn value(answer: &Response<Vec<u8>>, name: &str) -> String {
    let mut values = answer.headers().get_all(name).iter();
    let value = values.next().map(|value| value.to_str().unwrap());
    assert!(values.next().is_none(), "{name} is there twice");
    value.unwrap_or_default().to_owned()
}

pub fn body(answer: &Response<Vec<u8>>) -> String {
    String::from_utf8(answer.body().clone()).unwrap()
}
