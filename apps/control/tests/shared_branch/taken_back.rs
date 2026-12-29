//! An owner has taken a change back: the one question that the router asks (spec 13, "Taking it back"). `steps` is Ana's, and
//! Ben has joined it.

use crate::stage::{ANA, BEN, Stage, play};
use control::router::{OurPage, Show};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::system::Clock;
use yours_core::sharing::{Open, OwnersNo, SharedWish};
use yours_testkit::build::{family, main_app, person, version};
use yours_testkit::fleet::private;
use yours_testkit::ledger::{LedgerCall, LedgerFault};

const APP: &str = "the main app of release-1";

/// Ben uses it, and it is as open as it can be.
async fn joined() -> Stage {
    let stage = Stage::new().await;
    stage.moves_to(ANA, "steps").await;
    stage.moves_to(BEN, "steps").await;
    let wish = SharedWish {
        family: family("steps"),
        wishes: vec![],
        joined: [person(BEN)].into(),
        factory: None,
        open: Some(open(&stage)),
    };
    stage.ledger.add_shared_wish(&wish).await.unwrap();
    stage
}

fn open(stage: &Stage) -> Open {
    Open {
        offered: Some(stage.clock.now()),
        ..Open::default()
    }
}

async fn is_taken_back(stage: &Stage) {
    let was = open(stage);
    let now = Open {
        taken_back: Some(OwnersNo {
            by: person("teacher-1"),
            at: stage.clock.now(),
        }),
        ..was.clone()
    };
    let steps = family("steps");
    let changed = stage.ledger.change_open(&steps, Some(&was), &now);
    changed.await.unwrap();
}

/// From the next page on, also if it was open before. The author keeps it.
#[test]
fn everybody_but_the_author_gets_the_normal_app() {
    play(async {
        let stage = joined().await;
        let before = stage.opens(BEN, Show::Current).await;
        assert_eq!(before.shows("/").await, "steps");
        is_taken_back(&stage).await;
        assert_eq!(stage.ours(&before.get("/").await), OurPage::Moved);

        let tab = stage.opens(BEN, Show::Current).await;
        assert_eq!(tab.shows("/").await, APP);
        assert_eq!(stage.watch.leases().last(), Some(&main_app("release-1")));
        assert_eq!(tab.view.words, None, "our bar must not call it the change");
        assert!(tab.view.notice.is_some(), "nobody says why");

        let epoch = stage.epoch(ANA).await;
        let tab = stage.opens(ANA, Show::Current).await;
        assert_eq!(tab.shows("/").await, "steps");
        let own = private(&version("steps"), &person(ANA), epoch);
        assert_eq!(stage.watch.leases().last(), Some(&own));
        assert_eq!(tab.view.notice, None);
        stage.watch.assert_clean();
    });
}

/// A trial of it is over in the same way.
#[test]
fn a_trial_of_it_shows_the_normal_app_too() {
    play(async {
        let stage = joined().await;
        stage.back_to_main(BEN).await;
        stage.tries(BEN, "steps").await;
        let tab = stage.opens(BEN, Show::Trial).await;
        assert_eq!(tab.shows("/").await, "steps");
        is_taken_back(&stage).await;
        let tab = stage.opens(BEN, Show::Trial).await;
        assert_eq!(tab.shows("/").await, APP);
    });
}

/// **Without an answer nobody gets the version,** whichever question to the ledger fails. Beside it: without a failure and
/// without a no, Ben gets it.
#[test]
fn a_silent_ledger_never_opens_it() {
    play(async {
        let stage = joined().await;
        is_taken_back(&stage).await;
        let mut failed = 0;
        for good in 0..4 {
            for _ in 0..good {
                stage.ledger.faults.goes_well(LedgerCall::Read);
            }
            let faults = &stage.ledger.faults;
            faults.next(LedgerCall::Read, LedgerFault::Fails);
            if let Ok(view) = stage.view(BEN, Show::Current).await {
                assert_eq!(view.words, None, "after {good} good answers");
            } else {
                failed += 1;
            }
            stage.ledger.faults.forget();
        }
        assert!(failed >= 2, "the version, and then who may use it");
    });
}
