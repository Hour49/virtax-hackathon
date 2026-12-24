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
#[path = "wishes/more_log.rs"]
mod more_log;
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

    pub fn whole(_: &str) -> String {
        String::new()
    }
}

use browser::Shown;
use porter::Bad;
use stage::{BEN, play};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::sleep;
use town::{CLOCK, Person, SCRIPTS, STEPS, Town};
use yours_core::ports::model::ModelError;
use yours_core::version::WishState;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_testkit::live::{LiveCall, LiveFault};

const OTHER_WORDS: &str = "Call me on 0123 when it is done.";
const WHY: &str = "the text of an error page";
/// The reason that a fake gives when it fails. A real one can repeat a row, or lines that the AI wrote.
const REASON: &str = "a planned failure";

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

/// The first wish waits, for the AI and for the ledger. It panics, and then it is built. Before and after that,
/// forms are refused.
async fn makes_a_wish(town: &Town, ben: &mut Person, again: &mut Person) {
    let form = ben.opens("/").await;
    for typed in [OTHER_WORDS.repeat(200), String::new()] {
        ben.sends(&form, &typed).await;
    }
    let why = WHY.to_owned();
    town.porter
        .sends_away(STEPS, Bad::Says(ModelError::Refused { why }));
    ben.sends(&form, STEPS).await;
    sleep(Duration::from_secs(20)).await;
    ben.opens("/").await;
    town.porter.sends_away(STEPS, Bad::Panics);
    let (live, ledger) = (&town.stage().live.faults, &town.stage().ledger.faults);
    ledger.next(LedgerCall::SaveOperation, LedgerFault::Fails);
    sleep(Duration::from_secs(60)).await;
    town.porter.is_kind();
    sleep(Duration::from_secs(900)).await;

    ben.sends(&form, OTHER_WORDS).await;
    again.sends(&form, OTHER_WORDS).await;
    let mut foreign = ben.wish(&form, OTHER_WORDS);
    foreign.headers_mut().remove("origin");
    ben.browser.send(foreign).await;
    ledger.next(LedgerCall::Read, LedgerFault::Fails);
    ben.opens("/").await;
    // This one is not for us to log, so it gives another reason than `REASON`.
    live.next(LiveCall::Session, LiveFault::Lost);
    ben.sends(&form, OTHER_WORDS).await;
}

/// They say yes to the first wish. The second one can't start. The third one gets a no, and for some minutes it
/// can't be cleared away. To the last one, the AI says no.
async fn decides(town: &Town, ben: &mut Person) {
    let stage = town.stage();
    let yes = ben.opens("/trial/yes").await;
    let fails = LiveFault::Fails;
    stage.live.faults.next(LiveCall::ChangeAccess, fails);
    let yes = ben.presses(&yes, "/trial/yes").await;
    let mut page = ben.presses(&yes, "/trial/yes").await;
    let fails = LedgerFault::Fails;
    stage.ledger.faults.next(LedgerCall::Read, fails);
    ben.sends(&page, CLOCK).await;

    let fleet = &stage.fleet.faults;
    fleet.next(FleetCall::Publish, FleetFault::CannotStart);
    for words in [CLOCK, CLOCK] {
        ben.sends(&page, words).await;
        sleep(Duration::from_secs(1)).await;
        page = ben.opens("/").await;
    }
    let no = ben.opens("/trial/no").await;
    for _ in 0..3 {
        fleet.next(FleetCall::Retire, FleetFault::CannotStart);
    }
    ben.presses(&no, "/trial/no").await;
    sleep(Duration::from_secs(240)).await;
    page = ben.opens("/").await;
    ben.sends(&page, SCRIPTS).await;
    sleep(Duration::from_secs(1)).await;
}

/// The answer is every secret of the browsers, and the ID of the wish that had to wait.
async fn a_whole_visit() -> (Vec<String>, String) {
    let town = Town::new().await;
    let _works = town.works();
    let mut ben = town.signs_in(BEN).await;
    let mut again = town.signs_in(BEN).await;
    makes_a_wish(&town, &mut ben, &mut again).await;
    decides(&town, &mut ben).await;
    let not_built = ben.opens("/").await;
    let normal = ben.chooses(&not_built, "main").await;
    let mut secrets = normal.all("input[name=\"_form_id\"]", "value");
    for who in [&ben, &again] {
        let cookies = who.browser.cookies.values();
        secrets.extend(cookies.flat_map(|jar| jar.values().cloned()));
    }

    // Everything has really happened.
    use WishState::{Accepted, NotBuilt, Refused};
    let made = town.made().await;
    let states: Vec<_> = made.iter().map(|wish| wish.state).collect();
    assert_eq!(states, [Accepted, NotBuilt, Refused, NotBuilt]);
    let stage = town.stage();
    let (live, ledger) = (&stage.live.faults, &stage.ledger.faults);
    let left = live.left() + ledger.left() + stage.fleet.faults.left();
    assert_eq!(left, 0);
    (secrets, made[0].id.to_string())
}

/// No words of a person, nothing that the AI wrote, no reason that can repeat either of them, and no key. But
/// whoever runs this can see which wish waits, and that a trial can't be cleared away.
#[test]
fn the_log_has_the_trouble_and_nobodys_words() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let (secrets, waited) = tracing::subscriber::with_default(subscriber, || {
        tracing::info!("this log works");
        play(a_whole_visit())
    });
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("this log works"));
    assert!(secrets.len() >= 3, "{secrets:?}");
    let of_the_ai = ["The test opens", "<section>", "margin", "scripts"];
    let words = [STEPS, CLOCK, SCRIPTS, OTHER_WORDS, WHY, REASON];
    // `Debug` of a `Problem` and of a `Trying` has all of it.
    let whole = ["Later {", "Owner {", "Trying {"];
    let words = words.into_iter().chain(of_the_ai).chain(whole);
    let words = words.map(str::to_owned);
    for secret in secrets.into_iter().chain(words) {
        assert!(secret.len() >= 6, "{secret:?} says nothing");
        assert!(!log.contains(&secret), "{secret:?} is in the log:\n{log}");
    }
    let warnings = log.lines().filter(|line| line.contains("WARN"));
    let warnings: Vec<_> = warnings.collect();
    for about in [&waited, "settling"] {
        let is_there = warnings.iter().any(|line| line.contains(about));
        assert!(is_there, "no warning about {about}:\n{log}");
    }
}
