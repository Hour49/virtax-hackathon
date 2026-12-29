//! Everybody's pages come from the threads on which `Comparing` is asked, so the comparison itself has to run on another
//! one. Each runtime here has one thread: whoever keeps it busy keeps everybody else waiting.

use crate::tree::Tree;
use control::wiring::facts::{Comparing, WithFacts};
use control::wiring::releases::ReleaseFolder;
use serde_json::json;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use tokio::sync::Semaphore;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{PersonId, TestWorldId};
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::guest::Page;
use yours_core::ports::live::{Names, StoreError};
use yours_core::ports::updates::{Compared, FourWay, Itself, NewRelease, Twice, Worlds};
use yours_core::ports::versions::{CheckError, Observation, VisitError};
use yours_core::serves::World;
use yours_core::version::Verdict as Said;
use yours_testkit::answers::FakeApp;
use yours_testkit::build::{machine, person, release, school_time};
use yours_testkit::system::FakeClock;
use yours_updates::compare::{CompareInput, Comparison, Look, Reason, Verdict};

thread_local! {
    static IS_THE_SERVER: Cell<bool> = const { Cell::new(false) };
}

/// Holds a comparison until the test lets it go on.
struct Gate {
    begun: Semaphore,
    is_open: Mutex<bool>,
    opens: Condvar,
}

impl Gate {
    const fn new() -> Self {
        Self {
            begun: Semaphore::const_new(0),
            is_open: Mutex::new(false),
            opens: Condvar::new(),
        }
    }

    fn holds(&self) {
        // Nobody could open it then, so the test would never end.
        assert!(
            !IS_THE_SERVER.get(),
            "the comparison has the only thread of the server"
        );
        self.begun.add_permits(1);
        let is_open = self.is_open.lock().unwrap();
        drop(self.opens.wait_while(is_open, |is_open| !*is_open).unwrap());
    }

    async fn has_begun(&self) {
        self.begun.acquire().await.unwrap().forget();
    }

    fn open(&self) {
        *self.is_open.lock().unwrap() = true;
        self.opens.notify_all();
    }
}

/// Also after a test that failed: the end of a runtime waits for the threads that it lent.
struct OpensAtTheEnd(&'static Gate);

impl Drop for OpensAtTheEnd {
    fn drop(&mut self) {
        self.0.open();
    }
}

struct TwoPeople;

impl Names for TwoPeople {
    fn names<'a>(&'a self, _: &'a World) -> Answer<'a, BTreeMap<PersonId, String>, StoreError> {
        let people = ["pupil-1", "teacher-1"].map(|id| (person(id), format!("The name of {id}")));
        Box::pin(async move { Ok(people.into()) })
    }
}

/// Every page of every world is the same one.
fn comparing(compare: fn(&CompareInput) -> Comparison) -> Comparing {
    IS_THE_SERVER.set(true);
    let folder = ReleaseFolder::new(Tree::the_repo().at("releases"));
    let one_page = |_: &_| {
        Ok(Observation {
            page: Page {
                status: 200,
                headers: vec![("content-type".into(), "text/html; charset=utf-8".into())],
                body: b"<!doctype html><title>App</title><p>One page</p>".into(),
            },
            operations: vec![],
            form_id: None,
        })
    };
    Comparing {
        releases: WithFacts(Arc::new(folder)),
        observations: Arc::new(FakeApp::new(one_page)),
        names: Arc::new(TwoPeople),
        clock: Arc::new(FakeClock::new(school_time())),
        compare,
    }
}

fn worlds() -> [TestWorld; 5] {
    ["a", "a2", "a-plus", "b", "b-plus"].map(|name| TestWorld {
        id: TestWorldId::new(format!("world-{name}")).unwrap(),
        app: machine(&format!("app-{name}")),
        database: machine(&format!("database-{name}")),
        beside: None,
    })
}

fn second_release() -> NewRelease {
    let image = ImageRef::new(format!("app@sha256:{}", "b".repeat(64))).unwrap();
    NewRelease {
        id: release("release-2"),
        previous: Some(release("release-1")),
        app: AppSource::Image { reference: image },
        migrations: vec![],
        owner_checks: vec![],
        contract: 2.try_into().unwrap(),
        keeps: vec![],
        renames: vec![],
        label_renames: vec![],
        endless_pages: [].into(),
    }
}

async fn compares(four_way: &Comparing) -> Result<Compared, CheckError> {
    let check: Check = serde_json::from_value(json!({
        "version": 1,
        "names": { "links": [], "headings": [], "labels": [], "records": [] },
        "scenes": [{ "as": "pupil-1", "steps": [{ "open": "/" }, { "expect_status": 200 }] }],
    }))
    .unwrap();
    let [old, old_again, old_with_wish, new, new_with_wish] = &worlds();
    let worlds = Worlds {
        old_check: &check,
        new_check: &check,
        people: &[person("pupil-1")],
        release: &second_release(),
        old,
        old_again,
        old_with_wish,
        new,
        new_with_wish,
    };
    four_way.compare(&worlds).await
}

async fn looks_twice(four_way: &Comparing) -> Result<Itself, CheckError> {
    let [one, other, ..] = &worlds();
    let twice = Twice {
        release: &second_release(),
        one,
        other,
    };
    four_way.with_itself(&twice).await
}

fn all(input: &CompareInput, verdict: &Verdict) -> Comparison {
    let steps = input.steps.iter();
    Comparison {
        steps: steps.map(|key| (key.clone(), verdict.clone())).collect(),
        overall: verdict.clone(),
        unreached: [].into(),
    }
}

/// So the second pass has something to do: it looks for the pages that the owner will see.
fn a_person_decides(input: &CompareInput) -> Comparison {
    let reason = Reason {
        kind: Look::LooksDifferent,
        step: input.steps.first().cloned(),
        place: None,
    };
    all(input, &Verdict::NeedsPerson(reason))
}

#[tokio::test]
async fn others_get_their_turn_while_an_update_compares() {
    static GATE: Gate = Gate::new();
    fn waits(input: &CompareInput) -> Comparison {
        GATE.holds();
        a_person_decides(input)
    }
    let four_way = comparing(waits);
    let somebody_else = tokio::spawn(async {
        GATE.has_begun().await;
        GATE.open();
    });
    let compared = compares(&four_way).await.unwrap();
    assert_eq!(compared.verdict, Said::LooksDifferent);
    assert!(!compared.differs.unwrap().pairs.is_empty());
    somebody_else.await.unwrap();
}

#[tokio::test]
async fn others_get_their_turn_while_the_new_app_is_compared_with_itself() {
    static GATE: Gate = Gate::new();
    fn waits(input: &CompareInput) -> Comparison {
        GATE.holds();
        all(input, &Verdict::Same)
    }
    let four_way = comparing(waits);
    let somebody_else = tokio::spawn(async {
        GATE.has_begun().await;
        GATE.open();
    });
    assert_eq!(looks_twice(&four_way).await, Ok(Itself::Same));
    somebody_else.await.unwrap();
}

/// The owner stops the update in the middle. The first comparison goes on, and nobody hears what it found: not the next
/// one either.
#[tokio::test]
async fn what_a_comparison_finds_after_a_stop_goes_nowhere() {
    static GATE: Gate = Gate::new();
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    fn the_first_waits(input: &CompareInput) -> Comparison {
        if NUMBER.fetch_add(1, Ordering::Relaxed) == 0 {
            GATE.holds();
            return a_person_decides(input);
        }
        all(input, &Verdict::Same)
    }
    let _opens = OpensAtTheEnd(&GATE);
    let four_way = comparing(the_first_waits);
    tokio::select! {
        biased;
        ended = compares(&four_way) => panic!("nobody has opened the gate: {ended:?}"),
        () = GATE.has_begun() => {}
    }
    // The first one still waits.
    let next = compares(&four_way).await.unwrap();
    assert_eq!((next.verdict, next.differs), (Said::Passed, None));
}

/// A panic is no "the same" and no fault that we have found. A page can have caused it, so it is no `NotBegun` either: the
/// update would try again for ever. Its words can have a page in them, so nobody gets them.
#[tokio::test]
async fn a_panic_in_a_comparison_is_a_failure_with_our_own_words() {
    fn panics(input: &CompareInput) -> Comparison {
        panic!("{:?}", input.people)
    }
    let four_way = comparing(panics);
    let why = "the comparison did not come to its end".to_owned();
    let failed = CheckError::Visit(VisitError::Store(StoreError::Failed { why }));
    assert_eq!(compares(&four_way).await, Err(failed.clone()));
    assert_eq!(looks_twice(&four_way).await, Err(failed));
}
