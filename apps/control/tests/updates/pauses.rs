//! What happens after "not now".

use crate::stage::{Piece, Stage, go_on, not_now, over};
use control::updates::{FIRST_PAUSE, LONGEST_PAUSE, Standing};
use yours_core::ports::system::Clock;
use yours_core::time::Time;
use yours_testkit::build::school_time;
use yours_updates::run::How;

/// Goes on to one second before the next try, sees that nobody asked, and then that somebody did.
async fn next_try_is_after(stage: &Stage, seconds: u64) {
    let standing = stage.standing();
    let Standing::TriesAgain { at: tries_at, .. } = standing else {
        panic!("{standing:?}")
    };
    assert_eq!(tries_at, stage.clock.now().plus(seconds));
    stage.passes(seconds - 1).await;
    assert!(stage.said().is_empty(), "it asked before {seconds} s");
    stage.passes(1).await;
    assert_eq!(stage.said(), ["go on"], "after {seconds} s");
}

#[tokio::test(start_paused = true)]
async fn each_pause_is_twice_as_long_as_the_one_before_up_to_five_minutes() {
    assert_eq!((FIRST_PAUSE.as_secs(), LONGEST_PAUSE.as_secs()), (5, 300));
    let stage = Stage::new((0..10).map(|_| not_now("no room"))).await;
    assert_eq!(stage.said(), ["go on"]);
    let why = "no room".to_owned();
    let at = school_time().plus(5);
    assert_eq!(stage.standing(), Standing::TriesAgain { why, at });
    for seconds in [5, 10, 20, 40, 80, 160, 300, 300, 300] {
        next_try_is_after(&stage, seconds).await;
    }
    assert!(stage.is_running());
}

#[tokio::test(start_paused = true)]
async fn a_piece_that_works_sets_the_pause_back() {
    let three = || (0..3).map(|_| not_now("no room"));
    let pieces = three().chain([go_on()]).chain(three());
    let stage = Stage::new(pieces).await;
    stage.said();
    next_try_is_after(&stage, 5).await;
    next_try_is_after(&stage, 10).await;
    stage.passes(20).await;
    assert_eq!(stage.said(), ["go on", "go on"]);
    next_try_is_after(&stage, 5).await;
}

/// The computer asks for the time over the network, for example. Otherwise the update could stand still
/// for as long as the clock was wrong.
#[tokio::test(start_paused = true)]
async fn a_clock_that_goes_back_makes_no_pause_longer() {
    let pieces = [not_now("no room"), over(How::Switched)];
    let stage = Stage::new(pieces).await;
    stage.said();
    stage.passes(2).await;
    stage.clock.set(Time::from_seconds(1000).unwrap());
    stage.passes(60).await;
    assert_eq!(stage.said(), ["go on"]);
}

/// Given up, it would leave an update that nobody goes on with.
#[tokio::test(start_paused = true)]
async fn a_piece_that_panics_is_tried_again_and_never_given_up() {
    let panics = (0..12).map(|_| Piece::Panics);
    let stage = Stage::new(panics.chain([over(How::Switched)])).await;
    stage.said();
    for seconds in [5, 10, 20, 40, 80, 160, 300, 300, 300, 300, 300, 300] {
        assert!(stage.is_running());
        next_try_is_after(&stage, seconds).await;
    }
    assert!(matches!(stage.standing(), Standing::Over { .. }));
}
