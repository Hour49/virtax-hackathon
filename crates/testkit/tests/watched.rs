//! What the page "End our server" needs of the fakes: the name of each place where a program can end, and saves
//! that go through the pause.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use yours_core::operation::{Go, Hook, Moment, When};
use yours_core::ports::live::{DataError, Gate, LiveStore, ReleaseState};
use yours_core::serves::World;
use yours_testkit::build::{Visitor, extra, operation, person, put, release, step, version};
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::places::{At, Places};
use yours_testkit::run;
use yours_testkit::school::School;

type Heard = Arc<Mutex<Vec<(usize, At, String)>>>;

fn watched(places: Places) -> (Places, Heard) {
    let heard = Heard::default();
    let hears = heard.clone();
    let places = places.watched(Box::new(move |place| {
        let one = (place.number, place.at, place.name.to_owned());
        hears.lock().unwrap().push(one);
    }));
    (places, heard)
}

fn poll<T>(call: impl Future<Output = T>) -> Option<T> {
    match pin!(call)
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

fn moment(places: &Places, name: &str, when: When) -> Go {
    let operation = operation("update-1");
    places.at(&Moment {
        operation: &operation,
        step: name,
        when,
    })
}

#[test]
fn a_watch_hears_the_name_of_every_place_in_order() {
    let (places, heard) = watched(Places::default());
    assert_eq!(poll(places.around("capture", async { 7 })), Some(7));
    assert_eq!(moment(&places, "switch", When::Acted), Go::On);
    let expected = [
        (1, At::BeforeCall, "capture".to_owned()),
        (2, At::AfterCall, "capture".to_owned()),
        (3, At::Step(When::Acted), "switch".to_owned()),
    ];
    assert_eq!(*heard.lock().unwrap(), expected);
    assert_eq!(places.passed(), 3);
}

/// It hears of the end while the world is as the program leaves it: what comes after the place did not happen.
#[test]
fn it_hears_of_the_place_of_the_end_and_of_none_after_it() {
    for (end, expected) in [(1, vec![(1, false)]), (2, vec![(1, false), (2, true)])] {
        let done = Arc::new(AtomicBool::new(false));
        let heard = Arc::new(Mutex::new(vec![]));
        let (is_done, hears) = (done.clone(), heard.clone());
        let places = Places::ending_at(end).watched(Box::new(move |place| {
            let one = (place.number, is_done.load(Ordering::Relaxed));
            hears.lock().unwrap().push(one);
        }));
        let call = async { done.store(true, Ordering::Relaxed) };
        assert_eq!(poll(places.around("capture", call)), None);
        assert_eq!(done.load(Ordering::Relaxed), end == 2);
        assert_eq!(moment(&places, "switch", When::Before), Go::Stop);
        assert_eq!(poll(places.around("remove", async {})), None);
        assert_eq!(*heard.lock().unwrap(), expected);
    }
}

#[test]
fn it_hears_of_an_end_at_a_step() {
    let (places, heard) = watched(Places::ending_at(1));
    assert_eq!(moment(&places, "switch", When::Started), Go::Stop);
    let expected = [(1, At::Step(When::Started), "switch".to_owned())];
    assert_eq!(*heard.lock().unwrap(), expected);
}

/// The watch may save something itself, and that must not count as a place or wait for one.
#[test]
fn the_watch_can_use_the_fakes() {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    let looks = live.clone();
    let places = Places::default().watched(Box::new(move |_| {
        run(looks.close_gate(&World::Live)).unwrap();
        run(looks.open_gate(&World::Live)).unwrap();
    }));
    let call = async { run(live.gate(&World::Live)) };
    assert_eq!(poll(places.around("look", call)), Some(Ok(Gate::Open)));
    assert_eq!(places.passed(), 2);
}

/// A pupil on a wish of their own, whose records belong to it.
fn saver(live: &FakeLive) -> Visitor {
    use yours_core::ports::live::AccessChange;
    let to = yours_testkit::build::wish("steps");
    let id = person("pupil-1");
    let change = AccessChange::MoveTo(to);
    let now = yours_testkit::build::school_time();
    let access = run(live.change_access(&World::Live, &id, &change, now)).unwrap();
    Visitor::new("pupil-1").on(version("steps").as_str(), "steps", access.epoch())
}

fn saves(live: &FakeLive, who: &Visitor, key: &str) -> Result<(), DataError> {
    let write = put("steps", key, serde_json::json!(key));
    let who = who.clone().sends(key);
    run(live.save(&who.arrive(), step(1), &write, who.now)).map(|_| ())
}

fn has(live: &FakeLive, key: &str) -> bool {
    let record = extra("steps", key);
    run(live.record(&World::Live, &person("pupil-1"), &record))
        .unwrap()
        .is_some()
}

#[test]
fn one_planned_save_goes_through_the_pause_and_the_next_one_waits() {
    let live = FakeLive::new(School::invented(), release("release-1"));
    let who = saver(&live);
    run(live.close_gate(&World::Live)).unwrap();
    assert_eq!(saves(&live, &who, "a"), Err(DataError::GateClosed));
    live.faults.next(LiveCall::Save, LiveFault::ThroughThePause);
    assert_eq!(saves(&live, &who, "b"), Ok(()));
    assert_eq!(saves(&live, &who, "c"), Err(DataError::GateClosed));
    assert_eq!(
        ["a", "b", "c"].map(|key| has(&live, key)),
        [false, true, false]
    );
    assert_eq!(run(live.gate(&World::Live)), Ok(Gate::Closed));
    assert_eq!(live.faults.left(), 0);
}

#[test]
fn without_a_pause_it_is_a_save_like_any_other() {
    let live = FakeLive::new(School::invented(), release("release-1"));
    let who = saver(&live);
    live.faults.next(LiveCall::Save, LiveFault::ThroughThePause);
    assert_eq!(saves(&live, &who, "a"), Ok(()));
    assert!(has(&live, "a"));
    assert_eq!(live.faults.left(), 0);
}

/// Only the pause is off. Whoever may not save still can't.
#[test]
fn the_other_rules_hold_for_such_a_save() {
    let live = FakeLive::new(School::invented(), release("release-1"));
    let old = saver(&live);
    // Back on the same version, with a higher epoch.
    let _now = saver(&live);
    run(live.close_gate(&World::Live)).unwrap();
    live.faults.next(LiveCall::Save, LiveFault::ThroughThePause);
    let answer = saves(&live, &old, "a");
    assert!(matches!(answer, Err(DataError::Refused(_))), "{answer:?}");
    assert!(!has(&live, "a"));
}
