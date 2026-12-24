//! What the pages of wishes and the work on them leave in the log. A process of its own, for the reason given in
//! `frame/log.rs`.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "frame/browser.rs"]
mod browser;
#[path = "../../../crates/wishes/src/accept/tests/outside.rs"]
mod outside;
#[path = "wishes/porter.rs"]
mod porter;
#[path = "wishes/reader.rs"]
mod reader;
#[path = "router/stage.rs"]
mod stage;
#[path = "wishes/town.rs"]
mod town;
#[path = "router/watch.rs"]
mod watch;

/// The stage looks here in the router's own tests.
mod headers {
    pub fn assert_protected(_: &http::Response<Vec<u8>>) {}
}

/// The town looks here for how a page is known. With the real table, all its tests would run here, too.
mod words {
    #[derive(Debug, PartialEq)]
    pub struct Known;

    impl Known {
        pub fn read(_: u16, _: &str) -> Self {
            Self
        }
    }

    pub fn known_by(_: &str) -> Known {
        Known
    }
}

use porter::Bad;
use stage::{BEN, play};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::sleep;
use town::{CLOCK, SCRIPTS, STEPS, Town};
use yours_core::ports::model::ModelError;
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};

const OTHER_WORDS: &str = "Call me on 0123 when it is done.";
const WHY: &str = "the text of an error page";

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

/// Makes wishes that go wrong in many ways, tries one, says yes and goes back. Forms are refused and stores fail
/// on the way. The answer is every secret of the browser.
async fn a_whole_visit() -> Vec<String> {
    let town = Town::new().await;
    let _works = town.works();
    let mut ben = town.signs_in(BEN).await;
    let form = ben.opens("/").await;
    for typed in [OTHER_WORDS.repeat(200), String::new()] {
        ben.sends(&form, &typed).await;
    }
    // It waits, it panics, and then it is built.
    let why = WHY.to_owned();
    town.porter
        .sends_away(STEPS, Bad::Says(ModelError::Refused { why }));
    ben.sends(&form, STEPS).await;
    sleep(Duration::from_secs(20)).await;
    ben.opens("/").await;
    town.porter.sends_away(STEPS, Bad::Panics);
    sleep(Duration::from_secs(60)).await;
    town.porter.is_kind();
    sleep(Duration::from_secs(300)).await;

    ben.sends(&form, OTHER_WORDS).await;
    let mut again = town.signs_in(BEN).await;
    again.sends(&form, OTHER_WORDS).await;
    let mut foreign = ben.wish(&form, OTHER_WORDS);
    foreign.headers_mut().remove("origin");
    ben.browser.send(foreign).await;
    let (live, ledger) = (&town.stage().live.faults, &town.stage().ledger.faults);
    ledger.next(LedgerCall::Read, LedgerFault::Fails);
    ben.opens("/").await;
    live.next(LiveCall::Session, LiveFault::Fails);
    ben.sends(&form, OTHER_WORDS).await;

    let yes = ben.opens("/trial/yes").await;
    live.next(LiveCall::ChangeAccess, LiveFault::Fails);
    let yes = ben.presses(&yes, "/trial/yes").await;
    let own = ben.presses(&yes, "/trial/yes").await;
    ledger.next(LedgerCall::Read, LedgerFault::Fails);
    ben.sends(&own, CLOCK).await;
    let own = ben.sends(&own, SCRIPTS).await;
    sleep(Duration::from_secs(1)).await;
    let own = match own.status {
        200 => ben.opens("/").await,
        _ => own,
    };
    let normal = ben.chooses(&own, "main").await;
    let mut secrets = normal.all("input[name=\"_form_id\"]", "value");
    for who in [&ben, &again] {
        let cookies = who.browser.cookies.values();
        secrets.extend(cookies.flat_map(|jar| jar.values().cloned()));
    }
    // Everything has really happened.
    assert!(town.row(BEN).await.stored_trial().is_none());
    assert_eq!(town.made().await.len(), 2);
    assert_eq!(live.left() + ledger.left(), 0);
    secrets
}

/// No words of a person, nothing that the AI wrote, no reason that can repeat a text of an app, and no key.
#[test]
fn nobodys_words_are_in_the_log() {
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
    assert!(secrets.len() >= 3, "{secrets:?}");
    let of_the_ai = ["The test opens", "<section>", "margin", "scripts"];
    let words = [STEPS, CLOCK, SCRIPTS, OTHER_WORDS, WHY];
    let words = words.into_iter().chain(of_the_ai).map(str::to_owned);
    for secret in secrets.into_iter().chain(words) {
        assert!(secret.len() >= 6, "{secret:?} says nothing");
        assert!(!log.contains(&secret), "{secret:?} is in the log:\n{log}");
    }
}
