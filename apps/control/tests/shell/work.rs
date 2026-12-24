//! `Background`. tokio's clock moves only when everything waits.

use crate::stage::soon;
use control::shell::settings::Restarts;
use control::shell::work::{Background, Stop, Work, WorkError, WorkState};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::{Instant, sleep};
use yours_core::Answer;

const RESTARTS: Restarts = Restarts {
    most: 3,
    within: Duration::from_secs(60),
};
const LIMIT: Duration = Duration::from_secs(20);

/// What a run of a `Script` does.
#[derive(Debug, Clone, Copy)]
enum Act {
    /// Ends well by itself.
    End,
    Fail,
    Panic,
    /// Works for so long, then fails.
    FailAfter(Duration),
    /// Works until it is told to stop, then needs so long to end.
    UntilStop(Duration),
    /// Is told to stop and fails.
    FailAtStop,
    /// Does not listen.
    Forever,
}

/// Work that does one act after the other, the last one again and again.
struct Script {
    name: &'static str,
    acts: Vec<Act>,
    starts: AtomicU32,
    ends: Mutex<Vec<Instant>>,
}

fn script(name: &'static str, acts: &[Act]) -> Arc<Script> {
    Arc::new(Script {
        name,
        acts: acts.to_vec(),
        starts: AtomicU32::new(0),
        ends: Mutex::default(),
    })
}

impl Script {
    fn starts(&self) -> u32 {
        self.starts.load(Ordering::SeqCst)
    }
}

impl Work for Script {
    fn name(&self) -> &'static str {
        self.name
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        let failed = || {
            Err(WorkError {
                why: "planned".into(),
            })
        };
        Box::pin(async move {
            let run = self.starts.fetch_add(1, Ordering::SeqCst) as usize;
            // Starts without a pause would keep tokio's clock from moving, and the test from failing.
            if run > 100 {
                std::future::pending::<()>().await;
            }
            let result = match self.acts[run.min(self.acts.len() - 1)] {
                Act::End => Ok(()),
                Act::Fail => failed(),
                Act::Panic => panic!("planned"),
                Act::FailAfter(time) => {
                    sleep(time).await;
                    failed()
                }
                Act::UntilStop(time) => {
                    stop.asked().await;
                    sleep(time).await;
                    Ok(())
                }
                Act::FailAtStop => {
                    stop.asked().await;
                    failed()
                }
                Act::Forever => std::future::pending().await,
            };
            self.ends.lock().unwrap().push(Instant::now());
            result
        })
    }
}

const SOON: Act = Act::UntilStop(Duration::ZERO);

fn start(work: &[&Arc<Script>]) -> Background {
    let work = work.iter().map(|one| (*one).clone() as Arc<dyn Work>);
    Background::start(work.collect(), RESTARTS)
}

#[tokio::test(start_paused = true)]
async fn work_is_started_again_after_an_error_and_after_a_panic() {
    let shaky = script("shaky", &[Act::Fail, Act::Panic, SOON]);
    let background = start(&[&shaky]);
    sleep(Duration::from_secs(30)).await;
    assert_eq!(shaky.starts(), 3);
    assert_eq!(background.states(), [("shaky", WorkState::Running)]);
    assert!(soon(background.stop(LIMIT)).await.is_empty());
}

#[tokio::test(start_paused = true)]
async fn work_that_goes_on_failing_is_given_up_and_the_rest_goes_on() {
    for act in [Act::Fail, Act::Panic] {
        let broken = script("broken", &[act]);
        let steady = script("steady", &[SOON]);
        let background = start(&[&broken, &steady]);
        sleep(Duration::from_secs(600)).await;
        assert_eq!(broken.starts(), 1 + RESTARTS.most);
        let expected = [
            ("broken", WorkState::GaveUp),
            ("steady", WorkState::Running),
        ];
        assert_eq!(background.states(), expected);
        assert_eq!(steady.starts(), 1);
        assert!(soon(background.stop(LIMIT)).await.is_empty());
    }
}

/// A failure every 40 seconds is never more than two within a minute.
#[tokio::test(start_paused = true)]
async fn old_failures_do_not_count() {
    let rare = script("rare", &[Act::FailAfter(Duration::from_secs(40))]);
    let background = start(&[&rare]);
    sleep(Duration::from_secs(1000)).await;
    assert_eq!(background.states(), [("rare", WorkState::Running)]);
    assert!(rare.starts() > 20, "{}", rare.starts());
}

/// Otherwise work that fails at once keeps a processor busy until it is given up.
#[tokio::test(start_paused = true)]
async fn there_is_a_pause_before_the_next_start() {
    let broken = script("broken", &[Act::Fail]);
    let _background = start(&[&broken]);
    sleep(Duration::from_secs(600)).await;
    let ends = broken.ends.lock().unwrap();
    assert_eq!(ends.len(), 4);
    for pair in ends.windows(2) {
        assert!(pair[1] - pair[0] >= control::shell::work::PAUSE);
    }
}

#[tokio::test(start_paused = true)]
async fn work_that_is_done_is_not_started_again() {
    let once = script("once", &[Act::End]);
    let background = start(&[&once]);
    sleep(Duration::from_secs(600)).await;
    assert_eq!(once.starts(), 1);
    assert_eq!(background.states(), [("once", WorkState::Done)]);
}

/// Everything is asked at the same time, so ten pieces of work don't need ten times as long.
#[tokio::test(start_paused = true)]
async fn a_stop_waits_for_the_work_to_end() {
    let slow = Act::UntilStop(Duration::from_secs(15));
    let (first, second) = (script("first", &[slow]), script("second", &[slow]));
    let background = start(&[&first, &second]);
    sleep(Duration::from_secs(1)).await;
    let asked = Instant::now();
    assert!(soon(background.stop(LIMIT)).await.is_empty());
    assert_eq!(asked.elapsed(), Duration::from_secs(15));
    assert_eq!(first.ends.lock().unwrap().len(), 1);
    assert_eq!(second.ends.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn work_that_does_not_listen_is_dropped_after_the_limit() {
    let deaf = script("deaf", &[Act::Forever]);
    let good = script("good", &[SOON]);
    let background = start(&[&deaf, &good]);
    sleep(Duration::from_secs(1)).await;
    let asked = Instant::now();
    assert_eq!(soon(background.stop(LIMIT)).await, ["deaf"]);
    assert_eq!(asked.elapsed(), LIMIT);
    // Dropped, not left running: nothing else holds it.
    assert_eq!(Arc::strong_count(&deaf), 1);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_started_again_during_a_stop() {
    let sore = script("sore", &[Act::FailAtStop]);
    // This one is in its pause when the stop comes.
    let paused = script("paused", &[Act::Fail]);
    let background = start(&[&sore, &paused]);
    sleep(Duration::from_millis(1)).await;
    assert!(soon(background.stop(LIMIT)).await.is_empty());
    sleep(Duration::from_secs(600)).await;
    assert_eq!((sore.starts(), paused.starts()), (1, 1));
}
