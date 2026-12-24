//! The ledger may have stored what the owner said, although the answer is a failure. So the work looks
//! again. A lost "begin" is in `golden_2/lost_answer.rs`, with a real ledger row.

use crate::stage::{Piece, Stage, is_fine, over, question};
use control::updates::Standing;
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::live::StoreError;
use yours_updates::run::{How, NotDone, Now};

fn failures() -> [NotDone; 2] {
    let why = "no answer".to_owned();
    [
        LedgerError::Failed { why: why.clone() }.into(),
        StoreError::Failed { why }.into(),
    ]
}

async fn waits() -> Stage {
    let waits = Piece::Says(Now::WaitsForOwner(vec![question()]));
    let stage = Stage::new([waits, over(How::Switched)]).await;
    assert_eq!(stage.said(), ["go on"]);
    stage
}

#[tokio::test(start_paused = true)]
async fn after_a_failure_it_looks_what_became_of_an_answer() {
    for failure in failures() {
        let stage = waits().await;
        *stage.script.refuses.lock().unwrap() = Some(failure.clone());
        let said = stage.work.owner_says(&is_fine()).await;
        assert_eq!(said, Err(failure.clone()));
        stage.a_moment().await;
        assert_eq!(stage.said(), ["owner says true", "go on"], "{failure}");
        assert!(matches!(stage.standing(), Standing::Over { .. }));
    }
}

#[tokio::test(start_paused = true)]
async fn after_a_failure_it_looks_what_became_of_going_on_without_one() {
    for failure in failures() {
        let stage = waits().await;
        *stage.script.refuses.lock().unwrap() = Some(failure.clone());
        let said = stage.work.go_without_the_owner().await;
        assert_eq!(said, Err(failure.clone()));
        stage.a_moment().await;
        assert_eq!(stage.said(), ["without the owner", "go on"], "{failure}");
        assert!(matches!(stage.standing(), Standing::Over { .. }));
    }
}
