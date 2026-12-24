//! An update goes on by itself (spec 05, "Who calls the run"). The run is a script here. The same work
//! with the real run is in `golden_2`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

mod lost;
mod pauses;
mod stage;
mod stops;

use control::updates::Standing;
use stage::{Piece, Stage, go_on, is_fine, next_release, not_now, over, question, stopped, update};
use yours_core::version::UpdateState;
use yours_updates::run::{How, NotDone, Now};

const AN_HOUR: u64 = 3600;

fn waits() -> Piece {
    Piece::Says(Now::WaitsForOwner(vec![question()]))
}

fn waits_for_owner() -> Standing {
    let questions = vec![question()];
    Standing::WaitsForOwner { questions }
}

/// So a restart needs nobody either: this is all that a new program knows.
#[tokio::test(start_paused = true)]
async fn it_goes_on_piece_by_piece_until_the_update_is_over() {
    let how = How::Switched;
    let stage = Stage::new([go_on(), go_on(), go_on(), over(how.clone())]).await;
    assert_eq!(stage.said(), ["go on"; 4]);
    let update = update();
    assert_eq!(stage.standing(), Standing::Over { update, how });

    stage.passes(AN_HOUR).await;
    assert!(stage.said().is_empty(), "nobody has begun another one");
    assert!(stage.is_running());
}

#[tokio::test(start_paused = true)]
async fn it_begins_when_the_owner_says_so_and_not_before() {
    let stage = Stage::new([]).await;
    assert_eq!(stage.said(), ["go on"]);
    assert_eq!(stage.standing(), Standing::Nothing);
    stage.passes(AN_HOUR).await;
    assert!(stage.said().is_empty());

    stage.script.add([go_on(), Piece::Runs(Now::GoOn)]);
    let begun = stage.work.begin(&next_release()).await;
    assert_eq!(begun, Ok(update()));
    stage.a_moment().await;
    assert_eq!(stage.said(), ["begin release-2", "go on", "go on"]);
    assert_eq!(stage.standing(), Standing::Works);
}

#[tokio::test(start_paused = true)]
async fn it_waits_for_the_owner_as_long_as_it_takes() {
    let stage = Stage::new([go_on(), waits()]).await;
    assert_eq!(stage.said(), ["go on"; 2]);
    stage.passes(AN_HOUR).await;
    assert!(stage.said().is_empty());
    assert_eq!(stage.standing(), waits_for_owner());

    stage.script.add([waits(), go_on(), over(How::Switched)]);
    stage.work.owner_says(&is_fine()).await.unwrap();
    stage.a_moment().await;
    assert_eq!(stage.said(), ["owner says true", "go on"]);
    assert_eq!(stage.standing(), waits_for_owner(), "another question");

    stage.work.go_without_the_owner().await.unwrap();
    stage.a_moment().await;
    assert_eq!(stage.said(), ["without the owner", "go on", "go on"]);
    assert!(matches!(stage.standing(), Standing::Over { .. }));
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_is_refused_leaves_the_question_there() {
    let stage = Stage::new([waits(), waits(), waits()]).await;
    *stage.script.refuses.lock().unwrap() = Some(NotDone::Busy);
    let answered = stage.work.owner_says(&is_fine()).await;
    assert_eq!(answered, Err(NotDone::Busy));
    let without = stage.work.go_without_the_owner().await;
    assert_eq!(without, Err(NotDone::Busy));
    stage.a_moment().await;
    assert_eq!(stage.standing(), waits_for_owner());
}

/// The piece that is running may finish, and no other one begins.
#[tokio::test(start_paused = true)]
async fn when_the_program_ends_no_new_piece_begins() {
    for state in [UpdateState::Migrated, UpdateState::Ready] {
        let mut stage = Stage::in_state(state, [Piece::Runs(Now::GoOn), go_on()]).await;
        let background = stage.background.take().unwrap();
        let ends = tokio::spawn(background.stop(std::time::Duration::from_secs(20)));
        stage.a_moment().await;
        assert!(!ends.is_finished(), "{state:?}");
        assert_eq!(stage.said(), ["go on"], "{state:?}");
        stage.script.lets_the_piece_end();
        assert!(ends.await.unwrap().is_empty(), "{state:?}");
        assert_eq!(stage.said(), ["ended"], "{state:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn whatever_it_waits_for_it_ends_with_the_program() {
    for piece in [
        None,
        Some(waits()),
        Some(not_now("no room")),
        Some(over(stopped())),
    ] {
        let mut stage = Stage::new(piece).await;
        stage.said();
        let background = stage.background.take().unwrap();
        // The clock stands still, so no pause is over.
        let cut_off = background.stop(std::time::Duration::from_millis(100)).await;
        assert!(cut_off.is_empty());
        assert!(stage.said().is_empty());
    }
}
