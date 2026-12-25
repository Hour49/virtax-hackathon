//! The owner stops the update.

use crate::stage::{Piece, Script, Stage, not_now, over, question, stopped};
use control::updates::{NotStopped, OwnersUpdate, Standing};
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinHandle;
use yours_core::ports::ledger::LedgerError;
use yours_core::version::UpdateState;
use yours_updates::plan::Refused;
use yours_updates::run::{NotDone, Now};

/// Long in the tests' own time, so that only a stop that is forgotten reaches it.
const AN_HOUR: Duration = Duration::from_secs(3600);
const WHY: &str = "I changed my mind";
const STOP: &str = "stop: I changed my mind";

fn stops(stage: &Stage) -> JoinHandle<Result<(), NotStopped>> {
    let work: Arc<OwnersUpdate> = stage.work.clone();
    tokio::spawn(async move {
        let answer = tokio::time::timeout(AN_HOUR, work.stop(WHY)).await;
        answer.unwrap_or_else(|_| panic!("nobody ever answered"))
    })
}

fn refuses(script: &Script, why: NotDone) {
    *script.refuses.lock().unwrap() = Some(why);
}

#[tokio::test(start_paused = true)]
async fn a_test_is_cut_off_and_the_run_clears_up() {
    for state in [UpdateState::Copied, UpdateState::Migrated] {
        let stage = Stage::in_state(state, [Piece::Runs(Now::GoOn), over(stopped())]).await;
        let stop = stops(&stage);
        stage.a_moment().await;
        assert!(stop.is_finished(), "{state:?}");
        assert_eq!(stop.await.unwrap(), Ok(()));
        assert_eq!(stage.said(), ["go on", "cut off", STOP, "go on"]);
        assert!(matches!(stage.standing(), Standing::Over { .. }));
    }
}

/// People wait during a copy and a switch, and the others take only seconds.
#[tokio::test(start_paused = true)]
async fn every_other_piece_ends_first() {
    use UpdateState::{Done, Planned, Ready, Stopped, Switching, VersionsTested};
    let states = [Planned, VersionsTested, Ready, Switching, Done, Stopped];
    let unreadable = Err(LedgerError::Failed {
        why: "it is locked".to_owned(),
    });
    for state in states.map(Ok).into_iter().chain([unreadable]) {
        let pieces = [Piece::Runs(Now::GoOn), over(stopped())];
        let stage = Stage::with(state.clone(), pieces).await;
        let stop = stops(&stage);
        stage.a_moment().await;
        assert_eq!(stage.said(), ["go on"], "{state:?}");
        assert!(!stop.is_finished(), "{state:?}");
        stage.script.lets_the_piece_end();
        assert_eq!(stop.await.unwrap(), Ok(()), "{state:?}");
        stage.a_moment().await;
        assert_eq!(stage.said(), ["ended", STOP, "go on"], "{state:?}");
    }
}

/// While versions are tested, a new copy can be taken, and whoever saves waits until it is over. The tests after it are
/// cut off as always.
#[tokio::test(start_paused = true)]
async fn a_copy_in_the_middle_of_the_tests_ends_first() {
    let pieces = [Piece::CopiesAndRuns(Now::GoOn), over(stopped())];
    let stage = Stage::in_state(UpdateState::Migrated, pieces).await;
    let stop = stops(&stage);
    stage.a_moment().await;
    assert_eq!(stage.said(), ["go on"]);
    assert!(!stop.is_finished());
    stage.script.lets_the_piece_end();
    assert_eq!(stop.await.unwrap(), Ok(()));
    stage.a_moment().await;
    assert_eq!(stage.said(), ["the copy is over", "cut off", STOP, "go on"]);
}

/// The switch had begun already.
#[tokio::test(start_paused = true)]
async fn a_stop_that_comes_too_late_says_so_and_the_update_goes_on() {
    let pieces = [
        Piece::Runs(Now::GoOn),
        over(yours_updates::run::How::Switched),
    ];
    let stage = Stage::in_state(UpdateState::Ready, pieces).await;
    let late = NotDone::Refused(Refused::WrongState(UpdateState::Done));
    refuses(&stage.script, late.clone());
    let stop = stops(&stage);
    stage.a_moment().await;
    stage.script.lets_the_piece_end();
    assert_eq!(stop.await.unwrap(), Err(NotStopped::NotDone(late)));
    stage.a_moment().await;
    assert_eq!(stage.said(), ["go on", "ended", STOP, "go on"]);
}

/// Otherwise the update that somebody stopped could still switch everybody.
#[tokio::test(start_paused = true)]
async fn it_is_done_although_nobody_waits_for_the_answer() {
    for state in [UpdateState::Migrated, UpdateState::VersionsTested] {
        let stage = Stage::in_state(state, [Piece::Runs(Now::GoOn), over(stopped())]).await;
        let asked = tokio::time::timeout(Duration::ZERO, stage.work.stop(WHY)).await;
        assert!(asked.is_err(), "it had its answer at once");
        stage.a_moment().await;
        stage.script.lets_the_piece_end();
        stage.a_moment().await;
        let said = stage.said();
        assert_eq!(said[2..], [STOP, "go on"], "{state:?}: {said:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn it_needs_no_pause_and_no_answer_to_be_over() {
    let waits = Piece::Says(Now::WaitsForOwner(vec![question()]));
    for piece in [waits, not_now("no room")] {
        let stage = Stage::new([piece, over(stopped())]).await;
        let stop = stops(&stage);
        // The clock stands still.
        stage.a_moment().await;
        assert!(stop.is_finished());
        assert_eq!(stop.await.unwrap(), Ok(()));
        assert_eq!(stage.said(), ["go on", STOP, "go on"]);
        assert!(matches!(stage.standing(), Standing::Over { .. }));
    }
}

#[tokio::test(start_paused = true)]
async fn without_an_update_there_is_nothing_to_stop() {
    let stage = Stage::new([]).await;
    refuses(&stage.script, NotDone::NoUpdate);
    let stop = stops(&stage);
    stage.a_moment().await;
    assert!(stop.is_finished());
    let nothing = NotStopped::NotDone(NotDone::NoUpdate);
    assert_eq!(stop.await.unwrap(), Err(nothing));
    assert_eq!(stage.standing(), Standing::Nothing);
}

/// The owner still sees how the last one ended.
#[tokio::test(start_paused = true)]
async fn a_stop_after_the_end_changes_nothing() {
    let stage = Stage::new([over(stopped())]).await;
    let ended = stage.standing();
    assert!(matches!(ended, Standing::Over { .. }));
    refuses(&stage.script, NotDone::NoUpdate);
    let nothing = NotStopped::NotDone(NotDone::NoUpdate);
    assert_eq!(stops(&stage).await.unwrap(), Err(nothing));
    stage.a_moment().await;
    assert_eq!(stage.standing(), ended);
}

/// It was asked for before the program ended, so after the next start the update would go on.
#[tokio::test(start_paused = true)]
async fn it_is_done_before_the_program_ends() {
    let pieces = [Piece::Runs(Now::GoOn), Piece::Runs(Now::GoOn)];
    let mut stage = Stage::in_state(UpdateState::VersionsTested, pieces).await;
    let stop = stops(&stage);
    stage.a_moment().await;
    let background = stage.background.take().unwrap();
    let ends = tokio::spawn(background.stop(Duration::from_secs(20)));
    stage.a_moment().await;
    stage.script.lets_the_piece_end();
    assert!(ends.await.unwrap().is_empty());
    assert_eq!(stop.await.unwrap(), Ok(()));
    assert_eq!(stage.said(), ["go on", "ended", STOP]);
}

/// Nobody is there any more who could do it, and nobody waits for ever.
#[tokio::test(start_paused = true)]
async fn after_the_end_of_the_program_nobody_says_that_it_was_done() {
    let mut stage = Stage::new([Piece::Says(Now::WaitsForOwner(vec![question()]))]).await;
    let background = stage.background.take().unwrap();
    background.stop(Duration::from_secs(20)).await;
    let stop = stops(&stage);
    stage.a_moment().await;
    assert!(stop.is_finished());
    assert_eq!(stop.await.unwrap(), Err(NotStopped::ProgramEnds));
}
