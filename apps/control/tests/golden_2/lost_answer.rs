//! The ledger has stored what the owner said, and its answer got lost. Nobody presses the button again, and
//! the update goes on all the same (spec 05, "Who calls the run").

use crate::town::Town;
use control::shell::settings::Restarts;
use control::shell::work::Background;
use control::updates::{Connected, OwnersUpdate, Standing};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_testkit::build::release;
use yours_testkit::ledger::{LedgerCall, LedgerFault};
use yours_updates::run::{How, NotBegun};

#[tokio::test(start_paused = true)]
async fn an_update_whose_begin_got_lost_goes_on() {
    let town = Town::new().await;
    let run = Connected {
        updates: town.updates.clone(),
        ledger: town.ledger.clone(),
    };
    let work = Arc::new(OwnersUpdate::new(Arc::new(run), town.clock.clone()));
    let restarts = Restarts {
        most: 0,
        within: Duration::from_secs(60),
    };
    let _background = Background::start(vec![work.clone()], restarts);
    // It has looked, and there is nothing to do.
    sleep(Duration::from_millis(20)).await;
    assert_eq!(work.standing(), Standing::Nothing);

    let faults = &town.ledger.faults;
    faults.next(LedgerCall::Save, LedgerFault::FailsButDone);
    let begun = work.begin(&release("release-2")).await;
    assert!(matches!(begun, Err(NotBegun::Ledger(_))), "{begun:?}");
    for _ in 0..100_000 {
        if let Standing::Over { how, .. } = work.standing() {
            assert_eq!(how, How::Switched);
            return;
        }
        sleep(Duration::from_millis(1)).await;
    }
    panic!("it stands still: {:?}", work.standing());
}
