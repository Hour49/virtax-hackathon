//! The kept pages for real browsers: `evidence/browser/shown.js` starts it. `shown-stage CATCHER [bare]`:
//! the address that a hostile page wants to reach, and whether every protection is taken away. It listens on
//! this computer only, says its host in the first line, and ends with stdin.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use control::manage::updates::shown::{
    Address, Outside, SANDBOX, Settings, ShownPages, Side, Which,
};
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Limits, Restarts};
use control::shell::site::{Answered, Site};
use http::{HeaderValue, Request, Response};
use std::io::Read;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use yours_core::formats::Route;
use yours_core::ids::{BuildHash, Hash};
use yours_core::ports::kept_pages::{Differs, KeptPage, KeptPages, PagePair, SideBySide};
use yours_testkit::build::{school_time, update, version};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::system::{FakeClock, FakeIds};

/// Everything that tries to get out while the page loads. `CATCHER` is the other server.
const LOADS: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>loads</title>
<link rel="stylesheet" href="/style.css?v=1"><link rel="stylesheet" href="more.css">
<link rel="stylesheet" href="http://CATCHER/style"><link rel="preload" as="image" href="http://CATCHER/preload">
<style>@import url(http://CATCHER/import);#inline{color:rgb(0,0,255);background:url(http://CATCHER/background)}</style>
<meta http-equiv="refresh" content="1;url=http://CATCHER/refresh">
<script>document.documentElement.dataset.ran='yes';fetch('http://CATCHER/fetch')</script></head>
<body><h1 id="styled">styled</h1><p id="relative">relative</p><p id="inline">inline</p>
<img id="data" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7" alt="">
<img src="http://CATCHER/img" alt=""><iframe src="http://CATCHER/frame"></iframe>
<object data="http://CATCHER/object"></object><embed src="http://CATCHER/embed">
<video src="http://CATCHER/video" autoplay></video></body></html>"#;

/// Everything that needs a click. The ID of each is the path that the other server hears.
const CLICKS: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>clicks</title>
<link rel="stylesheet" href="/style.css?v=1"><link rel="stylesheet" href="more.css"></head>
<body><h1 id="styled">styled</h1><p id="relative">relative</p>
<p><a id="own" href="/tests">own</a> <a id="link" href="http://CATCHER/link">link</a>
<a id="blank" target="_blank" href="http://CATCHER/blank">blank</a>
<a id="top" target="_top" href="http://CATCHER/top">top</a>
<a id="ping" href="/tests" ping="http://CATCHER/ping">ping</a>
<a id="download" download href="http://CATCHER/download">download</a></p>
<form method="post" action="http://CATCHER/form"><button id="form">form</button></form></body></html>"#;

fn build() -> BuildHash {
    BuildHash(Hash::of(b"a build"))
}

fn page(html: &str, catcher: &str) -> KeptPage {
    let route = |text: &str| Route::new(text).unwrap();
    let style = "#styled{color:rgb(255,0,0);background:url(http://CATCHER/from-the-file)}";
    KeptPage {
        address: route("/messages/list?of=me"),
        html: html.replace("CATCHER", catcher),
        styles: [
            (route("/style.css?v=1"), style.replace("CATCHER", catcher)),
            (
                route("/messages/more.css"),
                "#relative{color:rgb(0,128,0)}".to_owned(),
            ),
        ]
        .into(),
    }
}

/// The router. Nothing here may ever ask it.
struct Router;

impl Site for Router {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        let mut answer = Response::new(b"the router was asked".to_vec());
        *answer.status_mut() = http::StatusCode::IM_A_TEAPOT;
        Box::pin(async { answer })
    }
}

/// A stand-in for our page with the frames, and the real addresses of the pages.
struct Front {
    pages: ShownPages,
    is_bare: bool,
}

impl Front {
    fn frame(&self, name: &str, address: &Address) -> String {
        let sandbox = format!("sandbox=\"{SANDBOX}\"");
        let sandbox = if self.is_bare { "" } else { &sandbox };
        let (origin, enter) = (&address.origin, address.enter.expose());
        format!(
            "<iframe id=\"{name}\" {sandbox} src=\"{origin}{enter}\" width=\"600\" height=\"500\"></iframe>"
        )
    }

    /// `/0` is the pair that loads, and `/1` the one to click on.
    fn look(&self, path: &str) -> Response<Vec<u8>> {
        let which = |side| Which {
            update: update("first"),
            version: version("steps"),
            build: build(),
            pair: usize::from(path == "/1"),
            side,
        };
        let [old, new] = [Side::Old, Side::New].map(|side| self.pages.address(which(side)));
        let frames = self.frame("old", &old) + &self.frame("new", &new);
        let html = format!("<!doctype html><title>manage</title><h1>manage</h1>{frames}");
        let mut answer = Response::new(html.into_bytes());
        let policy = format!(
            "default-src 'none'; frame-src {} {}; form-action 'self'; base-uri 'none'; frame-ancestors 'none'",
            old.origin, new.origin
        );
        let headers = answer.headers_mut();
        headers.insert("content-type", HeaderValue::from_static("text/html"));
        headers.insert(
            "content-security-policy",
            HeaderValue::from_str(&policy).unwrap(),
        );
        answer
    }
}

impl Site for Front {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let host = request.headers()["host"].to_str().unwrap();
            let mut answer = if host.starts_with("manage.") {
                self.look(request.uri().path())
            } else {
                self.pages.answer(request).await
            };
            if self.is_bare {
                for name in ["content-security-policy", "connection-allowlist"] {
                    answer.headers_mut().remove(name);
                }
            }
            answer
        })
    }
}

async fn front(host: &str, catcher: &str, is_bare: bool) -> Front {
    let kept = Arc::new(FakeKeptPages::default());
    let pair = |html: &str| PagePair {
        place: "a place".to_owned(),
        old: page(CLICKS, catcher),
        new: page(html, catcher),
        in_pieces: false,
    };
    let pages = SideBySide {
        update: update("first"),
        version: version("steps"),
        build: build(),
        differs: Differs {
            pairs: vec![pair(LOADS), pair(CLICKS)],
            left_out: vec![],
            in_pieces: false,
        },
    };
    kept.keep(&pages).await.unwrap();
    let outside = Outside {
        kept,
        clock: Arc::new(FakeClock::new(school_time())),
        ids: Arc::new(FakeIds::default()),
        router: Arc::new(Router),
    };
    Front {
        pages: ShownPages::new(outside, Settings::new("http", host)),
        is_bare,
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let (catcher, is_bare) = (args[1].clone(), args.len() > 2);
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    let runtime = builder.enable_all().build().unwrap();
    let shell = runtime.block_on(async {
        let bind = async || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let (public, data) = (bind().await, bind().await);
        let host = format!("localhost:{}", public.local_addr().unwrap().port());
        let site = Arc::new(front(&host, &catcher, is_bare).await);
        let entrance = |door: TcpListener| Entrance {
            door: Box::new(door),
            site: site.clone(),
        };
        let limits = Limits {
            request_time: Duration::from_secs(20),
            stop_time: Duration::from_secs(20),
            restarts: Restarts {
                most: 0,
                within: Duration::from_secs(1),
            },
        };
        let shell = Shell::start(entrance(public), entrance(data), vec![], limits);
        println!("{host}");
        shell
    });
    let _ = std::io::stdin().read_to_end(&mut vec![]);
    drop(shell);
}
