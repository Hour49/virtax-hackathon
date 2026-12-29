//! The same update, but the owner only begins it, and the work in the background does the rest (spec 05,
//! "Who calls the run"). Each rule of that work has a test in `updates/`.

use crate::town::{ANA, BEN, Town, VISITOR, ZOE};
use control::shell::settings::Restarts;
use control::shell::work::Background;
use control::updates::{Connected, OwnersUpdate, Standing};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{Gate, ReleaseState};
use yours_core::serves::World;
use yours_core::version::UpdateState;
use yours_testkit::build::release;
use yours_updates::run::How;

const RESTARTS: Restarts = Restarts {
    most: 0,
    within: Duration::from_secs(60),
};

/// One run of the program. Everything that it knows about the update is in the ledger.
pub fn starts(town: &Town) -> (Arc<OwnersUpdate>, Background) {
    let run = Connected {
        updates: town.updates.clone(),
        ledger: town.ledger.clone(),
    };
    let work = Arc::new(OwnersUpdate::new(Arc::new(run), town.clock.clone()));
    let background = Background::start(vec![work.clone()], RESTARTS);
    (work, background)
}

async fn ends(work: &OwnersUpdate) -> How {
    for _ in 0..100_000 {
        if let Standing::Over { how, .. } = work.standing() {
            return how;
        }
        sleep(Duration::from_millis(1)).await;
    }
    panic!("it never ended: {:?}", work.standing());
}

async fn state(town: &Town) -> UpdateState {
    town.ledger.updates().await.unwrap()[0].state
}

pub async fn is_in(town: &Town, wanted: UpdateState) {
    for _ in 0..100_000 {
        if state(town).await == wanted {
            return;
        }
        sleep(Duration::from_millis(1)).await;
    }
    panic!("it was never {wanted:?}");
}

#[tokio::test(start_paused = true)]
async fn the_owner_begins_an_update_and_everybody_gets_there() {
    let town = Town::new().await;
    let (work, _background) = starts(&town);
    work.begin(&release("release-2")).await.unwrap();
    assert_eq!(ends(&work).await, How::Switched);
    for name in [ANA, BEN, ZOE, VISITOR] {
        assert!(town.sees(name).await.contains("new app"), "{name}");
    }
}

/// The program is cut off when the update is in this state, and a new one starts. Nobody begins the update
/// again.
async fn restarts_in(wanted: UpdateState) -> (Town, How) {
    let town = Town::new().await;
    let (work, background) = starts(&town);
    work.begin(&release("release-2")).await.unwrap();
    is_in(&town, wanted).await;
    background.stop(Duration::ZERO).await;
    drop(work);
    assert_eq!(state(&town).await, wanted, "it went on without the program");
    let (work, _background) = starts(&town);
    let how = ends(&work).await;
    (town, how)
}

#[tokio::test(start_paused = true)]
async fn after_a_restart_it_goes_on_by_itself() {
    use UpdateState::{Copied, Migrated, Planned, Ready};
    for wanted in [Planned, Copied, Migrated, Ready] {
        let (town, how) = restarts_in(wanted).await;
        assert_eq!(how, How::Switched, "{wanted:?}");
        assert!(town.sees(ANA).await.contains("the wish steps works"));
    }
}

/// The new program ends the switch in the old release or in the new one, and lets the people in.
#[tokio::test(start_paused = true)]
async fn after_a_restart_in_the_switch_everybody_has_the_same_release() {
    let (town, how) = restarts_in(UpdateState::Switching).await;
    let app = match how {
        How::Switched => "new app",
        How::Stopped { .. } => "old app",
    };
    for name in [ANA, BEN, ZOE, VISITOR] {
        assert!(town.sees(name).await.contains(app), "{name}: not the {app}");
    }
    town.saves(ANA, "after the restart").await;
}

#[tokio::test(start_paused = true)]
async fn the_owner_stops_it_in_the_middle_of_a_test_and_nobody_is_moved() {
    use UpdateState::{Copied, Migrated};
    for wanted in [Copied, Migrated] {
        let town = Town::new().await;
        let (work, _background) = starts(&town);
        work.begin(&release("release-2")).await.unwrap();
        is_in(&town, wanted).await;
        work.stop("I changed my mind").await.unwrap();
        let How::Stopped { why } = ends(&work).await else {
            panic!("it has switched after {wanted:?}")
        };
        assert!(why.contains("I changed my mind"), "{why}");
        assert!(town.ledger.updates().await.unwrap()[0].cleared_up);
        for (name, wish) in [(ANA, "steps"), (BEN, "notes"), (ZOE, "dark")] {
            let page = town.sees(name).await;
            assert!(page.contains("old app"), "{name}: {page}");
            assert!(page.contains(&format!("the wish {wish} works")), "{page}");
        }
        // Nothing is in the way of the next one.
        work.begin(&release("release-2")).await.unwrap();
        for _ in 0..3 {
            sleep(Duration::from_millis(1)).await;
        }
        assert_eq!(ends(&work).await, How::Switched);
    }
}

async fn gate(town: &Town) -> Gate {
    ReleaseState::gate(&*town.live, &World::Live).await.unwrap()
}

/// Ana has saved something since the copy, so the tests take a second one. Whoever saves waits until it is over, also if
/// the owner stops the update meanwhile (spec 05, "Stop does not wait for a test").
#[tokio::test(start_paused = true)]
async fn a_stop_during_the_second_copy_is_done_when_people_can_save_again() {
    let town = Town::new().await;
    let (work, _background) = starts(&town);
    work.begin(&release("release-2")).await.unwrap();
    is_in(&town, UpdateState::Migrated).await;
    town.saves(ANA, "during the tests").await;
    for _ in 0..100_000 {
        if gate(&town).await == Gate::Closed {
            break;
        }
        sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(gate(&town).await, Gate::Closed, "there was no second copy");
    assert_eq!(state(&town).await, UpdateState::Migrated);
    work.stop("I changed my mind").await.unwrap();
    // The next piece of work would open it too, but only later, and not before the stop is stored.
    assert_eq!(gate(&town).await, Gate::Open);
    town.saves(ANA, "after the stop").await;
    assert!(matches!(ends(&work).await, How::Stopped { .. }));
}
