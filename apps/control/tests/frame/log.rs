//! What our page logs. A process of its own: `tracing` decides for the whole process which log lines
//! are wanted, so tests without a log next to this one would switch it off now and then.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod browser;
#[path = "../router/stage.rs"]
mod stage;
#[path = "../router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

use browser::{APP, MANAGE, Ours, TRY};
use control::frame::{FORM_ID, Pages, SIGN_IN, SIGN_OUT};
use control::router::{OurPage, OurPages, Typed};
use stage::{ANA, play};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use yours_testkit::live::{LiveCall, LiveFault};

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Signs in, goes everywhere, is refused, and meets a store that fails. The answer is every secret
/// that was on the way.
async fn a_whole_visit() -> Vec<String> {
    let ours = Ours::new().await;
    ours.stage.tries(ANA, "steps").await;
    let mut ana = ours.browser();
    let page = ana.signs_in(ANA).await;
    let mut secrets = page.all("iframe", "src");
    for host in [TRY, MANAGE] {
        let paths = ana.stops_before(host).await;
        let code = paths.last().unwrap();
        secrets.push(code.rsplit(['=', '?']).next().unwrap().to_owned());
        ana.open(host, code).await;
        ana.open(host, code).await;
    }
    ours.stage
        .live
        .faults
        .next(LiveCall::Session, LiveFault::Fails);
    ana.open(APP, "/").await;
    let wrong = [(FORM_ID, "a made-up form"), ("person", "a made-up person")];
    for action in [SIGN_IN, SIGN_OUT] {
        ana.send(ana.post(APP, action, &wrong)).await;
    }
    let typed = Typed(vec![("a field".into(), "what I typed".into())]);
    Pages.html(&OurPage::SaveUnknown { typed });
    let cookies = ana.cookies.values().flat_map(|jar| jar.values().cloned());
    secrets.extend(cookies);
    let source = secrets[0].split("code=").last().unwrap().to_owned();
    secrets[0] = source;
    let made_up = [
        "a made-up form",
        "a made-up person",
        "a field",
        "what I typed",
    ];
    secrets.extend(made_up.map(str::to_owned));
    secrets
}

#[test]
fn no_key_code_or_typed_text_is_in_the_log() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let secrets = tracing::subscriber::with_default(subscriber, || {
        tracing::info!("this log works");
        play(a_whole_visit())
    });
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("this log works"));
    assert!(secrets.len() >= 9, "{secrets:?}");
    for secret in secrets {
        assert!(secret.len() >= 7 && !log.contains(&secret), "{secret}");
    }
}
