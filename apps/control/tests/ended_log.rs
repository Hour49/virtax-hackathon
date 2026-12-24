//! A wish has ended and the owner has to look at it: what the log says about it, and what the owner reads. A process of
//! its own, for the reason given in `frame/log.rs`.
#![allow(
    dead_code,
    unused_imports,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

#[path = "frame/browser.rs"]
mod browser;
#[path = "manage_updates/office.rs"]
mod office;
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

use office::Office;
use stage::{BEN, play};
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::sleep;
use town::{CLOCK, STEPS, Town};
use yours_core::ids::{Hash, OperationId};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::version::WishState;
use yours_testkit::build::file;
use yours_testkit::fleet::{FleetCall, FleetFault};
use yours_testkit::ledger::FakeLedger;
use yours_wishes::accept::Problem;
use yours_wishes::build::{End, Look, No};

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

/// A wish that ended, what stands about it in our own words, and the text that nobody may see.
struct Ended {
    wish: String,
    says: &'static str,
    why: String,
}

/// The AI can't get the app for the first wish. The second one passes its check, and then it doesn't start.
async fn two_wishes(town: &Town) -> [Ended; 2] {
    let _works = town.works();
    let mut ben = town.signs_in(BEN).await;
    let bad = file("pages/home.php", "a line without an end");
    town.outside.lie_about(bad);
    let page = ben.opens("/").await;
    ben.sends(&page, STEPS).await;
    sleep(Duration::from_secs(1)).await;

    let good = file("pages/home.php", "<h1>Home</h1>\n");
    town.outside.lie_about(good);
    let fleet = &town.stage().fleet.faults;
    fleet.next(FleetCall::Publish, FleetFault::CannotStart);
    let page = ben.opens("/").await;
    ben.sends(&page, CLOCK).await;
    sleep(Duration::from_secs(1)).await;

    let made = town.made().await;
    let states: Vec<_> = made.iter().map(|wish| wish.state).collect();
    assert_eq!(states, [WishState::NotBuilt, WishState::NotBuilt]);
    let (builder, trials) =
        town.program(|program| (program.builder.clone(), program.trials.clone()));
    let first = match builder.look(&made[0].id).await {
        Ok(Look::Ended(End::No(No::Owner { why, .. }))) => why,
        other => panic!("{other:?}"),
    };
    let second = match trials.look(&made[1].author, &made[1].id).await {
        Err(Problem::Owner { why, .. }) => why,
        other => panic!("{other:?}"),
    };
    [
        Ended {
            wish: made[0].id.to_string(),
            says: "they are too large, or one of them is not plain text.",
            why: first,
        },
        Ended {
            wish: made[1].id.to_string(),
            says: "It passed its check, but it didn't start for the trial.",
            why: second,
        },
    ]
}

/// The owner's page over the same rows.
async fn page_of_the_owner(from: &FakeLedger) -> String {
    let office = Office::new().await;
    let to = &office.ours.stage.ledger;
    for row in from.versions().await.unwrap() {
        to.save_version(&row).await.unwrap();
        let trial = Hash::of(format!("try-wish/{}", row.id).as_bytes());
        for id in [row.id.as_str(), trial.as_str()] {
            let id = OperationId::new(id).unwrap();
            if let Some(operation) = from.operation(&id).await.unwrap() {
                to.add_operation(&operation).await.unwrap();
            }
        }
    }
    office.page().await.text()
}

#[test]
fn the_log_and_the_owner_hear_why_a_wish_has_ended() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .finish();
    let (ended, page) = tracing::subscriber::with_default(subscriber, || {
        play(async {
            let town = Town::new().await;
            let ended = two_wishes(&town).await;
            let page = page_of_the_owner(&town.stage().ledger).await;
            (ended, page)
        })
    });
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    for Ended { wish, says, why } in &ended {
        let is_it =
            |line: &&str| line.contains(wish) && line.contains("the owner has to look at it");
        let lines: Vec<_> = log.lines().filter(is_it).collect();
        assert!(
            matches!(lines[..], [line] if line.contains(says)),
            "{says}\n{log}"
        );
        assert!(page.contains(wish) && page.contains(says), "{says}\n{page}");

        assert!(why.len() >= 6, "{why:?} says nothing");
        assert!(!log.contains(why), "{why:?} is in the log:\n{log}");
        assert!(!page.contains(why), "{why:?} is on the page:\n{page}");
    }
    let at = |ended: &Ended| page.find(&ended.wish).unwrap();
    assert!(
        at(&ended[1]) < at(&ended[0]),
        "the newest is on top:\n{page}"
    );
    for words in [STEPS, CLOCK] {
        assert!(!page.contains(words), "{words:?} is on the page:\n{page}");
        assert!(!log.contains(words), "{words:?} is in the log:\n{log}");
    }
    assert!(!page.contains(BEN), "whose wish it is:\n{page}");
}
