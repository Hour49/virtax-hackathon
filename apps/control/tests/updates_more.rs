//! What whoever built the background work of an update found on the way. The tests that came first are in
//! `updates/`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// Shared with those tests, and not all of it is needed here.
#[allow(dead_code)]
#[path = "updates/stage.rs"]
mod stage;

use control::shell::settings::Restarts;
use control::shell::work::Background;
use control::updates::{NotStopped, OwnersUpdate, Run, Standing};
use stage::{Piece, Script, Stage, go_on, is_fine, next_release, not_now, over, question, stopped};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::{sleep, timeout};
use yours_core::Answer;
use yours_core::ids::{ReleaseId, UpdateId};
use yours_core::ports::ledger::LedgerError;
use yours_core::ports::system::Clock;
use yours_core::time::Time;
use yours_core::version::UpdateState;
use yours_testkit::build::school_time;
use yours_testkit::system::FakeClock;
use yours_updates::run::{How, NotBegun, NotDone, Now, OwnerSays};

const WHY: &str = "I changed my mind";
const STOP: &str = "stop: I changed my mind";

fn locked() -> NotDone {
    let why = "it is locked".to_owned();
    NotDone::Ledger(LedgerError::Failed { why })
}

/// The script, but the state and the answers to the owner come only when the test lets them, after the
/// script has noted the call.
struct Held {
    script: Arc<Script>,
    lets_go: Notify,
    stop_panics: AtomicBool,
}

impl Run for Held {
    fn going(&self) -> Answer<'_, Option<(UpdateId, UpdateState)>, LedgerError> {
        Box::pin(async {
            self.lets_go.notified().await;
            self.script.going().await
        })
    }

    fn begin<'a>(&'a self, to: &'a ReleaseId) -> Answer<'a, UpdateId, NotBegun> {
        Box::pin(async {
            let begun = self.script.begin(to).await;
            self.lets_go.notified().await;
            begun
        })
    }

    fn go_on(&self) -> Pin<Box<dyn Future<Output = Now> + Send + '_>> {
        self.script.go_on()
    }

    fn is_pausing(&self) -> bool {
        self.script.is_pausing()
    }

    fn owner_says<'a>(&'a self, answer: &'a OwnerSays) -> Answer<'a, (), NotDone> {
        Box::pin(async {
            let done = self.script.owner_says(answer).await;
            self.lets_go.notified().await;
            done
        })
    }

    fn go_without_the_owner(&self) -> Answer<'_, (), NotDone> {
        self.script.go_without_the_owner()
    }

    fn stop<'a>(&'a self, why: &'a str) -> Answer<'a, (), NotDone> {
        Box::pin(async {
            if self.stop_panics.swap(false, Ordering::Relaxed) {
                panic!("a mistake of ours");
            }
            self.script.stop(why).await
        })
    }
}

async fn held(pieces: impl IntoIterator<Item = Piece>) -> (Stage, Arc<Held>) {
    let script = Arc::new(Script::default());
    *script.state.lock().unwrap() = Some(Ok(UpdateState::Migrated));
    script.add(pieces);
    let run = Arc::new(Held {
        script: script.clone(),
        lets_go: Notify::new(),
        stop_panics: AtomicBool::new(false),
    });
    let clock = Arc::new(FakeClock::new(school_time()));
    let work = Arc::new(OwnersUpdate::new(run.clone(), clock.clone()));
    let restarts = Restarts {
        most: 0,
        within: Duration::from_secs(60),
    };
    let background = Some(Background::start(vec![work.clone()], restarts));
    let stage = Stage {
        script,
        clock,
        work,
        background,
    };
    stage.a_moment().await;
    (stage, run)
}

/// The update is in the ledger then, and nobody would go on with it before the next start.
#[tokio::test(start_paused = true)]
async fn an_update_goes_on_although_the_owner_left_while_it_began() {
    let (stage, _) = held([]).await;
    assert_eq!(stage.said(), ["go on"]);
    stage.script.add([over(How::Switched)]);
    let asked = timeout(Duration::ZERO, stage.work.begin(&next_release())).await;
    assert!(asked.is_err(), "it had its answer at once");
    stage.a_moment().await;
    assert_eq!(stage.said(), ["begin release-2", "go on"]);
}

/// The page that the owner gets after the click must not show the old end or the old question.
#[tokio::test(start_paused = true)]
async fn right_after_the_owners_call_it_works() {
    let stage = Stage::new([over(How::Switched)]).await;
    stage.work.begin(&next_release()).await.unwrap();
    assert_eq!(stage.standing(), Standing::Works);

    let stage = Stage::new([Piece::Says(Now::WaitsForOwner(vec![question()]))]).await;
    stage.work.owner_says(&is_fine()).await.unwrap();
    assert_eq!(stage.standing(), Standing::Works);
}

/// The run answers "busy" to the second of two callers, and then the stop would not be done.
#[tokio::test(start_paused = true)]
async fn a_stop_waits_until_the_owners_answer_is_stored() {
    let waits = Piece::Says(Now::WaitsForOwner(vec![question()]));
    let (stage, run) = held([waits, over(stopped())]).await;
    let work = stage.work.clone();
    let answers = tokio::spawn(async move { work.owner_says(&is_fine()).await });
    stage.a_moment().await;
    let work = stage.work.clone();
    let stops = tokio::spawn(async move { work.stop(WHY).await });
    stage.a_moment().await;
    assert_eq!(stage.said(), ["go on", "owner says true"]);
    run.lets_go.notify_one();
    stage.a_moment().await;
    assert_eq!(answers.await.unwrap(), Ok(()));
    assert_eq!(stops.await.unwrap(), Ok(()));
    assert_eq!(stage.said()[0], STOP);
}

/// While versions are tested, a new copy can be taken, and whoever saves waits until it is over. The tests after it are
/// cut off as always.
#[tokio::test(start_paused = true)]
async fn a_copy_in_the_middle_of_the_tests_ends_before_a_stop() {
    let stage = Stage::new([Piece::CopiesAndRuns(Now::GoOn), over(stopped())]).await;
    let work = stage.work.clone();
    let stops = tokio::spawn(async move { work.stop(WHY).await });
    stage.a_moment().await;
    assert_eq!(stage.said(), ["go on"]);
    assert!(!stops.is_finished());
    stage.script.lets_the_piece_end();
    stage.a_moment().await;
    assert_eq!(stage.said(), ["the copy is over", "cut off", STOP, "go on"]);
    assert_eq!(stops.await.unwrap(), Ok(()));
}

/// The piece may hold what the ledger needs before it can answer.
#[tokio::test(start_paused = true)]
async fn the_piece_goes_on_while_the_state_is_read() {
    let (stage, _run) = held([Piece::Runs(Now::GoOn), over(stopped())]).await;
    let work = stage.work.clone();
    let stops = tokio::spawn(async move { work.stop(WHY).await });
    stage.a_moment().await;
    stage.script.lets_the_piece_end();
    stage.a_moment().await;
    assert_eq!(stage.said(), ["go on", "ended", STOP, "go on"]);
    assert_eq!(stops.await.unwrap(), Ok(()));
}

/// A click too many is no error.
#[tokio::test(start_paused = true)]
async fn two_stops_at_once_are_one() {
    let stage = Stage::new([Piece::Runs(Now::GoOn), over(stopped())]).await;
    let (one, two) = tokio::join!(stage.work.stop(WHY), stage.work.stop("again"));
    assert_eq!((one, two), (Ok(()), Ok(())));
    stage.a_moment().await;
    assert_eq!(stage.said(), ["go on", "cut off", STOP, "go on"]);
}

/// Nobody knows then that it was not done. Any piece before the next try could be the switch.
#[tokio::test(start_paused = true)]
async fn a_stop_that_fails_unheard_is_tried_again_before_any_piece() {
    let stage = Stage::new([Piece::Runs(Now::GoOn), over(stopped())]).await;
    *stage.script.refuses.lock().unwrap() = Some(locked());
    let asked = timeout(Duration::ZERO, stage.work.stop(WHY)).await;
    assert!(asked.is_err(), "it had its answer at once");
    stage.a_moment().await;
    assert_eq!(stage.said(), ["go on", "cut off", STOP]);
    let why = locked().to_string();
    let at = school_time().plus(5);
    assert_eq!(stage.standing(), Standing::TriesAgain { why, at });

    stage.passes(5).await;
    assert_eq!(stage.said(), [STOP]);
    *stage.script.refuses.lock().unwrap() = None;
    stage.passes(10).await;
    assert_eq!(stage.said(), [STOP, "go on"]);
    assert!(matches!(stage.standing(), Standing::Over { .. }));
}

/// The owner sees the failure and decides again. A stop that comes later by itself would be a surprise.
#[tokio::test(start_paused = true)]
async fn a_stop_that_fails_is_not_tried_again_when_the_owner_knows() {
    let stage = Stage::new([Piece::Runs(Now::GoOn), go_on(), over(How::Switched)]).await;
    *stage.script.refuses.lock().unwrap() = Some(locked());
    let answer = stage.work.stop(WHY).await;
    assert_eq!(answer, Err(NotStopped::NotDone(locked())));
    stage.passes(60).await;
    assert_eq!(stage.said(), ["go on", "cut off", STOP, "go on", "go on"]);
}

#[tokio::test(start_paused = true)]
async fn a_stop_that_panics_does_not_end_the_work() {
    let (stage, run) = held([not_now("no room"), over(stopped())]).await;
    run.stop_panics.store(true, Ordering::Relaxed);
    let answer = stage.work.stop(WHY).await;
    assert!(matches!(
        answer,
        Err(NotStopped::NotDone(NotDone::Ledger(_)))
    ));
    stage.a_moment().await;
    assert!(stage.is_running());
    assert_eq!(stage.said(), ["go on", "go on"]);
}

/// Otherwise the owner reads that it is tried again in some years.
#[tokio::test(start_paused = true)]
async fn after_the_clock_went_back_the_next_try_is_shown_by_the_new_time() {
    let stage = Stage::new([not_now("no room")]).await;
    stage.clock.set(Time::from_seconds(1000).unwrap());
    sleep(Duration::from_secs(1)).await;
    let why = "no room".to_owned();
    let at = stage.clock.now().plus(5);
    assert_eq!(stage.standing(), Standing::TriesAgain { why, at });
}

#[tokio::test(start_paused = true)]
async fn whoever_waits_for_a_stop_is_told_when_the_program_is_cut_off() {
    let mut stage = Stage::in_state(UpdateState::Ready, [Piece::Runs(Now::GoOn)]).await;
    let work = stage.work.clone();
    let stops = tokio::spawn(async move { work.stop(WHY).await });
    stage.a_moment().await;
    let background = stage.background.take().unwrap();
    assert_eq!(background.stop(Duration::ZERO).await, ["update"]);
    let answer = timeout(Duration::from_secs(1), stops).await;
    assert_eq!(answer.unwrap().unwrap(), Err(NotStopped::ProgramEnds));
}

#[tokio::test(start_paused = true)]
async fn while_a_piece_runs_nobody_reads_that_it_is_tried_again_later() {
    let stage = Stage::new([not_now("no room"), Piece::Runs(Now::GoOn)]).await;
    stage.passes(5).await;
    assert_eq!(stage.said(), ["go on"; 2]);
    assert_eq!(stage.standing(), Standing::Works);
}

/// `Background` starts work again after a panic. The owner must be able to stop the update after it, too.
#[tokio::test(start_paused = true)]
async fn when_the_work_starts_again_it_takes_stops_again() {
    let mut stage = Stage::new([not_now("no room")]).await;
    let background = stage.background.take().unwrap();
    background.stop(Duration::ZERO).await;
    assert_eq!(stage.work.stop(WHY).await, Err(NotStopped::ProgramEnds));
    let restarts = Restarts {
        most: 0,
        within: Duration::from_secs(60),
    };
    stage.background = Some(Background::start(vec![stage.work.clone()], restarts));
    stage.a_moment().await;
    let answer = timeout(Duration::from_secs(1), stage.work.stop(WHY)).await;
    assert_eq!(answer.unwrap(), Ok(()));
}
